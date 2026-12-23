// Release builds open without a console window. Debug builds keep it, for their output.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::args().nth(1).as_deref() == Some("mcp") {
        #[cfg(windows)]
        keep_pipes();
        return tables::serve_mcp();
    }
    tables::start();
}

/// Keeps the agent's pipes out of the app that `mcp` opens. Windows hands them on to every program
/// started, and an agent waiting for them to close would wait for the app to quit.
#[cfg(windows)]
fn keep_pipes() {
    use std::os::windows::io::{AsRawHandle, RawHandle};
    const HANDLE_FLAG_INHERIT: u32 = 1;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetHandleInformation(handle: RawHandle, mask: u32, flags: u32) -> i32;
    }
    for handle in [
        std::io::stdin().as_raw_handle(),
        std::io::stdout().as_raw_handle(),
        std::io::stderr().as_raw_handle(),
    ] {
        // SAFETY: These are this process's own, open until it ends. One that's missing is refused.
        unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
    }
}
