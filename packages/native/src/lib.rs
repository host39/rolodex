//! What the installed apps give the web app that a browser does not have (`apps/web/src/shell.ts`
//! is the other side). The page asks through the plugin `shell`. Contacts and keys are only handled
//! in the page and in the secret store of the system, never here.

#[cfg(not(target_os = "android"))]
mod computer;
mod server;

use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Wry};

use crate::server::Server;

/// The commands of the page. The permission of each app lists the same names (`build.rs`).
pub fn shell() -> TauriPlugin<Wry> {
    let builder = Builder::new("shell");
    #[cfg(target_os = "android")]
    let builder = builder.invoke_handler(tauri::generate_handler![server::send]);
    #[cfg(not(target_os = "android"))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        server::send,
        computer::keep,
        computer::recall,
        computer::forget,
        computer::save,
        computer::visit,
    ]);
    builder
        .setup(|app, _api| {
            #[cfg(target_os = "android")]
            app.manage(Server::new(
                _api.register_android_plugin("com.host39.rolodex", "ShellPlugin")?,
            ));
            #[cfg(not(target_os = "android"))]
            app.manage(Server::default());
            Ok(())
        })
        .build()
}
