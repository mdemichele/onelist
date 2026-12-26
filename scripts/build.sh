#!/usr/bin/env bash
# Builds the site into dist/. Needs Rust, the wasm32-unknown-unknown target and wasm-bindgen-cli.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --manifest-path engine/Cargo.toml --release --lib --target wasm32-unknown-unknown --locked
rm -rf dist && cp -r site dist
wasm-bindgen --target web --no-typescript --out-dir dist/pkg engine/target/wasm32-unknown-unknown/release/onelist_engine.wasm
ls -l dist/pkg
