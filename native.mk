# The Tauri app (`apps/dap`) is its own Cargo workspace (`apps/dap/README.md`): the root targets
# never build it, since it needs WebKitGTK.

.PHONY: native-check

native-check:
	cargo fmt --all --check --manifest-path apps/dap/Cargo.toml
	cargo clippy --locked --all-targets --manifest-path apps/dap/Cargo.toml -- -D warnings
	cargo test --locked --manifest-path apps/dap/Cargo.toml
