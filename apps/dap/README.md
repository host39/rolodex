# Rolodex for Linux

This Tauri 2 window displays the [Rolodex web client](../web/README.md) running on the same trusted machine. The Python service must be running on `http://127.0.0.1:8765`. The desktop app neither starts the service nor holds the vault key.

## Run Locally

Install Rust and the [Tauri Linux prerequisites](https://v2.tauri.app/start/prerequisites/). On Debian 13, install the build tools and WebKitGTK development libraries.

```sh
sudo apt-get install build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev
```

Complete the [web setup](../web/README.md) first. From the repository root, start the trusted client in one terminal. Leave it running.

```sh
rolodex-web --dist apps/web/dist --port 8765
```

From a second terminal at the repository root, run the desktop window.

```sh
cargo run --locked --manifest-path apps/dap/Cargo.toml
```

Enter only the unlock code printed by your own local service. The initial port check establishes that a process is listening. It cannot authenticate that process. Close the window before stopping the service. If the service restarts, use its new code.

## Permissions and Checks

The shell has no application IPC handlers, native plugins or granted Tauri capabilities. It withholds the Tauri invocation key, uses an ephemeral web session and blocks new windows and navigation away from the exact HTTP loopback origin. The service supplies the web content and its security policy. External profiles, telephone and mail links cannot open from this window. Use the browser client when you need external links or browser download handling.

This standalone Cargo workspace keeps Linux system dependencies out of the vault API build. Run checks from `apps/dap`.

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
```
