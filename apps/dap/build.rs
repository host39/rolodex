use tauri_build::{Attributes, DefaultPermissionRule, InlinedPlugin};

fn main() {
    let plugin = |commands| {
        InlinedPlugin::new()
            .commands(commands)
            .default_permission(DefaultPermissionRule::AllowAllCommands)
    };
    let attributes = Attributes::new()
        .plugin(
            "shell",
            plugin(&["send", "keep", "recall", "forget", "save", "visit"]),
        )
        .plugin("assistant", plugin(&["listen", "answer"]));
    tauri_build::try_build(attributes).expect("the Tauri build step failed");
}
