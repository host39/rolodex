//! Rolodex for Linux (`apps/dap/README.md`). `rolodex` opens the web app in a window. `rolodex mcp`
//! is what an assistant starts, and it asks the open window.

mod assistant;
mod mcp;

use std::process::ExitCode;

use tauri::Manager;

fn main() -> ExitCode {
    let is_done = match std::env::args().nth(1).as_deref() {
        Some("mcp") => mcp::serve().is_ok(),
        _ => open().is_ok(),
    };
    if is_done {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn open() -> tauri::Result<()> {
    tauri::Builder::default()
        // Two windows would write to one storage.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                // Whether a window may come to the front is up to the desktop.
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(rolodex_native::shell())
        .plugin(assistant::plugin())
        .run(tauri::generate_context!())
}
