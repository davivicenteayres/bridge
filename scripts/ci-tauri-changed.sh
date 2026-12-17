#!/usr/bin/env bash
set -euo pipefail
touched=false
while IFS= read -r file || [ -n "$file" ]; do
  case $file in
    tauri/* | .github/workflows/ci.yml | scripts/smoke-tauri.sh | scripts/smoke-tauri.ps1 | scripts/read-image-text.swift | \
      scripts/weigh-tauri.sh | scripts/weigh-tauri.ps1 | scripts/weigh-process.swift | scripts/test-weigh.ps1 | scripts/console-window-tauri.ps1 | \
      scripts/check-forbidden.sh | scripts/ci-tauri-changed.sh | scripts/ci-ok.sh | scripts/test-ci-rules.sh | \
      scripts/ci-cargo-deny.sh | scripts/pack-installer.sh | scripts/fixtures/deny-forbidden-license/* | Tests/shared/*)
      touched=true
      ;;
  esac
done
echo "$touched"
