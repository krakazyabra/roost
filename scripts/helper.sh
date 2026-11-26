#!/bin/sh
# Builds the helper and puts it where the bundler picks it up to ship inside the app.
set -e
cd "$(dirname "$0")/.."
cargo build --release -p roost-helper
mkdir -p src-tauri/binaries
cp target/release/roost-helper src-tauri/binaries/roost-helper-aarch64-apple-darwin
