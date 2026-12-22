//! Rolodex for Android (`apps/apk/README.md`): the web app, with what `packages/native` and the
//! Kotlin in `gen/android` add to it.

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(rolodex_native::shell())
        .run(tauri::generate_context!())
        .expect("Rolodex could not start");
}
