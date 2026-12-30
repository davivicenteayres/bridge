#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../tauri"
triple=$(rustc --print host-tuple)
suffix=""
case $triple in *windows*) suffix=.exe ;; esac
cargo build --release --locked --config host/size.toml -p bridge-host --bin bridge-host
mkdir -p src-tauri/binaries
cp "target/release/bridge-host$suffix" "src-tauri/binaries/bridge-host-$triple$suffix"
echo "stage-host: src-tauri/binaries/bridge-host-$triple$suffix pronto pro instalador."
