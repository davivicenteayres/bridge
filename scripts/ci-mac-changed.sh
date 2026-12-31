#!/usr/bin/env bash
set -euo pipefail
touched=false
seen=0
while IFS= read -r file || [ -n "$file" ]; do
  [ -n "$file" ] || continue
  seen=$((seen + 1))
  case $file in
    Sources/* | Tests/* | Resources/* | Package.* | .github/*) touched=true ;;
    tauri/prova/* | tauri/host/* | tauri/core/* | tauri/Cargo.toml | tauri/Cargo.lock | tauri/rust-toolchain.toml) touched=true ;;
    tauri/*.rs | tauri/*.ts | tauri/*.tsx | tauri/*.css | tauri/*.html | tauri/*.toml | tauri/*.lock) ;;
    scripts/*.ps1 | docs/*.md | scripts/regua-windows.json) ;;
    AGENTS.md | CHANGELOG.md | DESIGN.md | README.md | SECURITY.md) ;;
    *) touched=true ;;
  esac
done
[ "$seen" -gt 0 ] || touched=true
echo "$touched"
