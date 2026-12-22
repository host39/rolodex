#!/bin/sh
# Builds packages/wasm for the web app, into apps/web/wasm. The wasm-bindgen command has to be
# exactly the version in Cargo.toml (`make tools`).
set -eu

cd "$(dirname "$0")/.."

cargo build --locked --profile wasm --package rolodex-wasm \
  --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir apps/web/wasm --out-name rolodex \
  "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/wasm/rolodex_wasm.wasm"
