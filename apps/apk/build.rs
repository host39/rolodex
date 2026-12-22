fn main() {
    // `send` is in `packages/native`, the others in `ShellPlugin.kt`. `trusted` is missing here,
    // because only the app itself asks for it.
    let shell = tauri_build::InlinedPlugin::new()
        .commands(&[
            "send", "keep", "recall", "forget", "save", "visit", "paint", "allowed", "allow",
            "names", "name", "unname", "clear",
        ])
        .default_permission(tauri_build::DefaultPermissionRule::AllowAllCommands);
    tauri_build::try_build(tauri_build::Attributes::new().plugin("shell", shell))
        .expect("the Tauri build step failed");
}
