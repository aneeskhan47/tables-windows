//! What Windows does differently: where tables are kept, how agents reach the app, where other
//! apps and synced folders are, and how Tables installs itself.

use std::cell::Cell;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use interprocess::local_socket as pipe;
use interprocess::local_socket::traits::{Listener as _, Stream as _};
use interprocess::local_socket::{GenericNamespaced, ToNsName};
use rune::prefs::Prefs;
use rune_update::win_install::{ProductSpec, WinFileAssoc, run_if_asked_with_product};

use crate::app::APP_ID;
use crate::connect::Kind;

/// Where tables are kept. An app from the Microsoft Store, as Claude is, gives the programs it
/// starts a private copy of AppData, so tables kept there would differ between a window that an
/// agent opened and one that a person did.
fn data_dir() -> Option<PathBuf> {
    Some(std::env::home_dir()?.join(".tables"))
}

pub fn prefs() -> Prefs {
    let Some(path) = data_dir().map(|dir| dir.join("prefs.json")) else {
        return Prefs::open(APP_ID);
    };
    // The first Windows builds kept them in AppData.
    if !path.exists()
        && let Some(old) = Prefs::open(APP_ID).path().filter(|p| p.is_file())
        && let Some(dir) = path.parent()
    {
        std::fs::create_dir_all(dir).ok();
        std::fs::copy(old, &path).ok();
    }
    Prefs::at(path)
}

/// Installs or removes Tables if that's what this launch is for, and doesn't return then.
pub fn install_if_asked() {
    let spec = || {
        // This lists Tables under Open With, and leaves the files with the app that has them.
        let opens = |ext| WinFileAssoc::new(ext, "").with_description("Delimited Text");
        let exe = concat!(env!("CARGO_PKG_NAME"), ".exe");
        Some(
            ProductSpec::new("Tables", APP_ID, exe, env!("CARGO_PKG_VERSION"))
                .with_publisher("Tables")
                .with_file_types(vec![opens("csv"), opens("tsv")]),
        )
    };
    run_if_asked_with_product(spec, data_dir);
}

/// The files among a launch's arguments, which is how Windows opens them with an app.
pub fn files(args: &[OsString], dir: Option<&Path>) -> Vec<PathBuf> {
    let dir = dir.unwrap_or(Path::new(""));
    let paths = args.iter().map(|arg| dir.join(arg));
    paths.filter(|path| path.is_file()).collect()
}

// The pipe that agents reach the app by. These have the parts of `UnixListener` and `UnixStream`
// that `mcp` uses, so that it reads the same on every system.

/// A pipe's name for a path, since pipes aren't files. Only this person can write to it.
fn name(path: &Path) -> io::Result<pipe::Name<'static>> {
    let path = path.to_string_lossy().to_lowercase();
    let hash = path.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{APP_ID}.agent.{hash:016x}").to_ns_name::<GenericNamespaced>()
}

pub struct Listener(pipe::Listener);

impl Listener {
    pub fn bind(path: &Path) -> io::Result<Self> {
        let options = pipe::ListenerOptions::new().name(name(path)?);
        options.create_sync().map(Self)
    }

    pub fn incoming(&self) -> impl Iterator<Item = io::Result<Stream>> {
        std::iter::repeat_with(|| self.0.accept().map(Stream::new))
    }
}

pub struct Stream {
    pipe: Arc<pipe::Stream>,
    timeout: Cell<Option<Duration>>,
}

impl Stream {
    fn new(pipe: pipe::Stream) -> Self {
        Self {
            pipe: Arc::new(pipe),
            timeout: Cell::default(),
        }
    }

    pub fn connect(path: &Path) -> io::Result<Self> {
        pipe::Stream::connect(name(path)?).map(Self::new)
    }

    #[allow(clippy::unnecessary_wraps)] // As `UnixStream` has it.
    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.timeout.set(timeout);
        Ok(())
    }
}

impl Read for &Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let Some(timeout) = self.timeout.get() else {
            return (&*self.pipe).read(buf);
        };
        // A pipe's reads have no time limit of their own. One that's given up on ends with the
        // other side.
        let (send, done) = mpsc::channel();
        let (pipe, len) = (self.pipe.clone(), buf.len());
        std::thread::spawn(move || {
            let mut got = vec![0; len];
            let read = (&*pipe).read(&mut got);
            drop(pipe);
            send.send(read.map(|n| {
                got.truncate(n);
                got
            }))
            .ok();
        });
        let got = done
            .recv_timeout(timeout)
            .map_err(|_| io::ErrorKind::TimedOut)??;
        buf[..got.len()].copy_from_slice(&got);
        Ok(got.len())
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        (&*self).read(buf)
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        (&*self.pipe).write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        (&*self.pipe).flush()
    }
}

// Other apps

fn user_registry() -> winreg::RegKey {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
}

/// The folders of apps from the Microsoft Store, and of Claude from its own installer.
pub fn apps(home: &Path) -> Vec<PathBuf> {
    const PACKAGES: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
    let mut found = Vec::new();
    if let Ok(packages) = user_registry().open_subkey(PACKAGES) {
        let ours = |name: &String| {
            [Kind::Claude, Kind::ChatGpt]
                .iter()
                .any(|k| name.starts_with(package(*k)))
        };
        for name in packages.enum_keys().flatten().filter(ours) {
            let root = packages
                .open_subkey(name)
                .and_then(|key| key.get_value::<String, _>("PackageRootFolder"));
            found.extend(root.map(PathBuf::from));
        }
    }
    found.push(home.join(r"AppData\Local\AnthropicClaude"));
    found
}

/// How the names of an app's packages start. The earlier ChatGPT app, `OpenAI.ChatGPT-Desktop`,
/// has no servers of its own.
fn package(kind: Kind) -> &'static str {
    match kind {
        Kind::Claude => "Claude_",
        Kind::ChatGpt => "OpenAI.Codex_",
    }
}

/// The program in an app's folder, if it's the app asked for.
pub fn program(kind: Kind, folder: &Path) -> Option<PathBuf> {
    let name = folder.file_name()?.to_str()?;
    let names: &[&str] = match kind {
        Kind::Claude if name == "AnthropicClaude" => &["claude.exe"],
        _ if !name.starts_with(package(kind)) => return None,
        Kind::Claude => &[r"app\claude.exe"],
        Kind::ChatGpt => &[r"app\ChatGPT.exe", r"app\Codex.exe"],
    };
    let mut programs = names.iter().map(|name| folder.join(name));
    programs.find(|program| program.is_file())
}

/// Claude's settings. Its Store version has kept them in two places, neither where its other
/// version does.
pub fn claude_settings(home: &Path) -> PathBuf {
    let local = home.join(r"AppData\Local");
    let inside = |dir: PathBuf, rest: &str| {
        (std::fs::read_dir(dir).into_iter().flatten().flatten())
            .filter(|e| {
                let name = e.file_name().to_string_lossy().to_lowercase();
                name.starts_with("claude_")
            })
            .map(|e| e.path().join(rest))
            .find(|dir| dir.is_dir())
    };
    inside(local.join("Claude-Data"), "")
        .or_else(|| inside(local.join("Packages"), r"LocalCache\Roaming\Claude"))
        .unwrap_or_else(|| home.join(r"AppData\Roaming\Claude"))
        .join("claude_desktop_config.json")
}

// Synced folders

/// The synced drives on this computer.
pub fn drives() -> Vec<(String, PathBuf)> {
    let Some(home) = std::env::home_dir() else {
        return Vec::new();
    };
    let business = ["OneDriveConsumer", "OneDriveCommercial", "OneDrive"];
    let mut found: Vec<PathBuf> = vec![home.join("iCloudDrive"), home.join("Dropbox")];
    found.extend(dropbox(&home));
    found.extend(google_drive(&home));
    found.extend(business.iter().filter_map(std::env::var_os).map(PathBuf::from));
    let mut drives: Vec<(String, PathBuf)> = Vec::new();
    for dir in found {
        if dir.is_dir() && !drives.iter().any(|(_, d)| *d == dir) {
            drives.push((service(&dir).unwrap_or_default(), dir));
        }
    }
    drives.retain(|(name, _)| !name.is_empty());
    drives.sort();
    drives
}

/// Where Dropbox says it keeps its files, since they can be moved.
fn dropbox(home: &Path) -> Vec<PathBuf> {
    let info = [r"AppData\Local", r"AppData\Roaming"]
        .iter()
        .find_map(|dir| std::fs::read(home.join(dir).join(r"Dropbox\info.json")).ok());
    let info: serde_json::Value = info
        .and_then(|text| serde_json::from_slice(&text).ok())
        .unwrap_or_default();
    let accounts = info.as_object().into_iter().flatten();
    (accounts.filter_map(|(_, a)| a["path"].as_str()))
        .map(PathBuf::from)
        .collect()
}

/// Google Drive is a drive of its own, G unless the person picked another letter.
fn google_drive(home: &Path) -> Vec<PathBuf> {
    if !home.join(r"AppData\Local\Google\DriveFS").is_dir() {
        return Vec::new();
    }
    let kept: String = user_registry()
        .open_subkey(r"Software\Google\DriveFS")
        .and_then(|key| key.get_value("PerAccountPreferences"))
        .unwrap_or_default();
    let kept: serde_json::Value = serde_json::from_str(&kept).unwrap_or_default();
    let accounts = kept["per_account_preferences"].as_array();
    let mut letters: Vec<String> = (accounts.into_iter().flatten())
        .filter_map(|a| a["value"]["mount_point_path"].as_str())
        .map(|at| at.trim_end_matches([':', '\\']).to_string())
        .collect();
    if letters.is_empty() {
        letters.push("G".into());
    }
    (letters.iter().map(|at| format!(r"{at}:\My Drive").into())).collect()
}

/// What people call the synced drive a folder is in.
pub fn service(dir: &Path) -> Option<String> {
    dir.iter().map(|part| part.to_string_lossy()).find_map(|part| {
        // A work account's is `OneDrive - Company`.
        match &*part {
            "iCloudDrive" => Some("iCloud Drive".into()),
            "My Drive" => Some("Google Drive".into()),
            name if name.starts_with("OneDrive") || name.starts_with("Dropbox") => Some(name.into()),
            _ => None,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pipe_carries_a_line_each_way_and_gives_up_on_silence() {
        use std::io::{BufRead, BufReader};
        let path = std::env::temp_dir().join(format!("tables-pipe-{}", std::process::id()));
        assert!(Stream::connect(&path).is_err());
        let listener = Listener::bind(&path).unwrap();
        assert!(Listener::bind(&path).is_err(), "one app at a time");
        let server = std::thread::spawn(move || {
            let mut calls = listener.incoming().flatten();
            let mut stream = calls.next().unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            stream.write_all(line.to_uppercase().as_bytes()).unwrap();
            // The second says nothing.
            let quiet = calls.next().unwrap();
            quiet.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
            BufReader::new(&quiet).read_line(&mut line).unwrap_err().kind()
        });
        // Longer than one read.
        let sent = "é".repeat(20_000);
        let mut stream = Stream::connect(&path).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        writeln!(stream, "{sent}").unwrap();
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).unwrap();
        assert_eq!(line.trim(), sent.to_uppercase());
        let _quiet = Stream::connect(&path).unwrap();
        assert_eq!(server.join().unwrap(), io::ErrorKind::TimedOut);
    }

    #[test]
    fn a_launch_opens_the_files_it_names_and_not_its_options() {
        let dir = std::env::temp_dir().join(format!("tables-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let csv = dir.join("Café costs.csv");
        std::fs::write(&csv, "Item,Cost\n").unwrap();
        let args = |all: &[&str]| all.iter().map(OsString::from).collect::<Vec<_>>();
        let whole = csv.to_str().unwrap();
        assert_eq!(files(&args(&[whole, crate::mcp::BEHIND]), None), [csv.clone()]);
        assert_eq!(files(&args(&["Café costs.csv", "gone.csv"]), Some(&dir)), [csv]);
        assert!(files(&args(&[crate::mcp::BEHIND]), Some(&dir)).is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn synced_folders_go_by_their_services_names() {
        let at = |dir: &str| service(Path::new(dir));
        assert_eq!(at(r"C:\Users\t\iCloudDrive\Tables").unwrap(), "iCloud Drive");
        assert_eq!(at(r"G:\My Drive\Tables").unwrap(), "Google Drive");
        assert_eq!(at(r"C:\Users\t\OneDrive - Acme\Tables").unwrap(), "OneDrive - Acme");
        assert_eq!(at(r"C:\Users\t\Documents\Tables"), None);
    }

    #[test]
    fn claudes_settings_are_found_where_its_version_keeps_them() {
        let home = std::env::temp_dir().join(format!("tables-claude-{}", std::process::id()));
        let ends = |end: &str| {
            let path = claude_settings(&home);
            assert!(path.ends_with(Path::new(end).join("claude_desktop_config.json")), "{path:?}");
        };
        ends(r"AppData\Roaming\Claude");
        let store = r"AppData\Local\Packages\Claude_abc\LocalCache\Roaming\Claude";
        std::fs::create_dir_all(home.join(store)).unwrap();
        ends(store);
        let moved = r"AppData\Local\Claude-Data\claude_abc";
        std::fs::create_dir_all(home.join(moved)).unwrap();
        ends(moved);
        std::fs::remove_dir_all(&home).ok();
    }
}
