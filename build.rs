//! Gives the Windows program its icon, version and manifest. Other systems need nothing here.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        use rune_update::win_install::resources::{Resources, embed};
        use std::path::Path;

        let resources = Resources::new(
            Path::new("assets/windows/icon.ico"),
            Path::new("assets/windows/app.manifest"),
            "tables.exe",
            env!("CARGO_PKG_VERSION"),
        )
        .names("Tables", "Tables", "Tables");
        embed(&resources).expect("the icon and manifest are in assets/windows");
    }
}
