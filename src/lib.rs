//! Tables: a small, quick spreadsheet.

#![forbid(unsafe_code)]

mod actions;
#[cfg(not(target_arch = "wasm32"))]
mod agent;
mod app;
#[cfg(not(target_arch = "wasm32"))]
mod connect;
mod edit;
mod engine;
mod grid;
#[cfg(not(target_arch = "wasm32"))]
mod mcp;
mod samples;
mod store;
mod swipe;
#[cfg(not(target_arch = "wasm32"))]
mod sync;
mod theme;
mod ui;
#[cfg(test)]
mod ui_tests;
#[cfg(unix)]
mod update;
#[cfg(windows)]
mod windows;

use app::App;
use rune::{AppSpec, Titlebar, Tx};
#[cfg(not(target_arch = "wasm32"))]
use rune::{MenuItem, Shortcut};

fn spec(init: fn() -> App) -> AppSpec<App> {
    AppSpec {
        // Windows keeps its window buttons beside the toolbar's own, which takes more room.
        min_size: Some((if cfg!(windows) { 880.0 } else { 720.0 }, 420.0)),
        families: if cfg!(target_os = "macos") {
            ("system-ui", "ui-monospace")
        } else {
            ("Inter", "ui-monospace")
        },
        poll: Some(App::poll),
        on_key: Some(App::key),
        ..AppSpec::new("Tables", (1180.0, 760.0), init, ui::view)
    }
}

fn build(init: fn() -> App) -> rune::App<App> {
    let app = rune::App::new(spec(init))
        .titlebar(Titlebar::new(ui::BAR_H))
        .on_popup_menu(|s: &mut App, request, _| s.menu = Some(request))
        .on_close(leave)
        .on_quit(leave);
    #[cfg(not(target_arch = "wasm32"))]
    let app = menus()
        .into_iter()
        .fold(app, rune::App::menu_item)
        .on_open_files(open_files);
    // Windows starts the app again for a file, and that one hands its arguments to this one.
    #[cfg(windows)]
    let app = app.on_open_args(|s, launch, tx| {
        open_files(s, &windows::files(&launch.args, launch.cwd.as_deref()), tx);
    });
    app
}

#[cfg(not(target_arch = "wasm32"))]
fn open_files(s: &mut App, paths: &[std::path::PathBuf], tx: &mut Tx) {
    for path in paths {
        s.open_file(path, tx);
    }
    // The system leaves a minimized window in the Dock.
    tx.focus_window("main");
}

/// Keeps everything typed so far before the window goes.
fn leave(s: &mut App, tx: &mut Tx) {
    s.settle(tx);
    #[cfg(not(target_arch = "wasm32"))]
    s.flush();
}

/// The Mac menu bar. Undo, Cut, Copy, Paste and Select All are in the standard Edit menu, which
/// sends the same keys the grid listens for.
#[cfg(not(target_arch = "wasm32"))]
fn menus() -> Vec<MenuItem<App>> {
    macro_rules! item {
        ($menu:literal, $title:literal, $id:literal) => {
            MenuItem::new($title, |s: &mut App, tx: &mut Tx| {
                s.command($id, tx);
            })
            .id($id)
            .menu($menu)
        };
        ($menu:literal, $title:literal, $id:literal, $keys:literal) => {{
            let item = item!($menu, $title, $id);
            match $keys.parse::<Shortcut>() {
                Ok(keys) => item.key_equivalent(keys),
                Err(_) => item,
            }
        }};
    }
    let items = vec![
        item!("File", "New Table", "new", "cmd+n"),
        item!("File", "Import CSV…", "import", "cmd+o"),
        item!("File", "Export CSV…", "export", "cmd+shift+e"),
        MenuItem::separator().menu("File"),
        item!("File", "Keep Tables in Folder…", "folder"),
        item!("File", "Connect Claude or ChatGPT…", "agents"),
        item!("Format", "Bold", "bold", "cmd+b"),
        item!("Format", "Italic", "italic", "cmd+i"),
        MenuItem::separator().menu("Format"),
        item!("Format", "Automatic", "auto"),
        item!("Format", "Number", "number"),
        item!("Format", "Currency", "currency"),
        item!("Format", "Percent", "percent"),
        item!("Format", "Date", "date"),
        item!("Format", "Plain Text", "text"),
        item!("Table", "Insert Row Above", "row-above"),
        item!("Table", "Insert Row Below", "row-below"),
        item!("Table", "Insert Column Before", "col-left"),
        item!("Table", "Insert Column After", "col-right"),
        MenuItem::separator().menu("Table"),
        item!("Table", "Delete Rows", "delete-rows"),
        item!("Table", "Delete Columns", "delete-cols"),
        MenuItem::separator().menu("Table"),
        item!("Table", "Sort Ascending", "sort-up"),
        item!("Table", "Sort Descending", "sort-down"),
        item!("Table", "Fill Down", "fill-down", "cmd+d"),
        item!("Table", "Fill Right", "fill-right", "cmd+r"),
        item!("View", "Show or Hide Sidebar", "sidebar", "cmd+\\"),
    ];
    #[cfg(unix)]
    if cfg!(target_os = "macos") {
        // Without a menu named, it goes under About in the app's own.
        let updates = MenuItem::new("Check for Updates…", |s: &mut App, _| s.updates.check());
        return std::iter::once(updates).chain(items).collect();
    }
    items
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    // Windows starts a program again each time it's opened. A second one brings the first forward.
    #[cfg(windows)]
    {
        windows::install_if_asked();
        if !rune::single_instance(app::APP_ID) {
            return;
        }
        rune::set_app_icon_resource(1);
    }
    let app = build(App::launch);
    // The files this launch is for, before the first frame as on a Mac.
    #[cfg(windows)]
    {
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        let files = windows::files(&args, std::env::current_dir().ok().as_deref());
        if !files.is_empty() {
            app.handle().update(move |s, tx| open_files(s, &files, tx));
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let app = {
        let handle = app.handle();
        app.on_ready(move |_| {
            sync::start(handle.clone());
            mcp::listen(handle.clone());
            connect::start(handle.clone());
            #[cfg(unix)]
            if cfg!(target_os = "macos") {
                update::start(handle.clone());
            }
        })
    };
    #[cfg(not(target_arch = "wasm32"))]
    let app = {
        if std::env::args().any(|a| a == mcp::BEHIND) {
            app.open_inactive()
        } else {
            app
        }
    };
    app.run();
}

/// Serves Tables to a local agent over standard input and output.
#[cfg(not(target_arch = "wasm32"))]
pub fn serve_mcp() {
    mcp::serve();
}
