#!/usr/bin/env bash
set -euo pipefail
touched=false
while IFS= read -r file || [ -n "$file" ]; do
  case $file in
    tauri/* | .github/workflows/ci.yml | scripts/smoke-tauri.ps1 | scripts/trace-tauri.ps1 | scripts/weigh-tauri.ps1 | scripts/warm-tauri.ps1 | scripts/test-weigh.ps1 | \
      scripts/ruler.ps1 | scripts/glass-line.ps1 | scripts/test-glass-line.ps1 | scripts/page-wait.ps1 | scripts/test-page-wait.ps1 | scripts/test-console-of.ps1 | scripts/windows-clear.ps1 | scripts/test-windows-clear.ps1 | scripts/test-windows-side.ps1 | scripts/test-windows-fetch.ps1 | scripts/test-old-git.sh | Sources/BridgeCore/SideFolder.swift | scripts/test-windows-kept.ps1 | Sources/BridgeCore/KeptOptions.swift | Sources/BridgeCore/BackgroundSessions.swift | Sources/BridgeCore/FreshSessions.swift | Sources/BridgeCore/WindowsCommands.swift | scripts/size-tauri.ps1 | scripts/erase-windows.ps1 | scripts/english-windows.ps1 | scripts/find-portuguese.py | scripts/demo-in-portuguese.json | scripts/update-windows.ps1 | scripts/update-alive-windows.ps1 | scripts/real-list-windows.ps1 | scripts/get-claude.sh | scripts/test-ruler.ps1 | scripts/regua-windows.json | \
      scripts/check-forbidden.sh | scripts/ci-tauri-changed.sh | scripts/ci-ok.sh | scripts/test-ci-rules.sh | \
      scripts/check-test-login.sh | scripts/login-windows.ps1 | scripts/window-hands.ps1 | scripts/buttons-hands.ps1 | scripts/buttons-windows.ps1 | scripts/commands-windows.ps1 | scripts/imitated-hello.sh | scripts/first-agent-windows.ps1 | scripts/get-caddy.sh | scripts/ci-accounts.sh | scripts/ci-cargo-deny.sh | scripts/pack-installer.sh | scripts/check-app-commands.sh | scripts/fixtures/deny-forbidden-license/* | Tests/shared/* | \
      scripts/side-by-side.py | scripts/prints-app.sh | scripts/ci-mac-prints.sh | scripts/ci-mac-proof.sh | Resources/demo-story.json | Resources/themes.json | Resources/text-sizes.json | Resources/first-open.json | Resources/open-on-windows.md | Resources/words/*)
      touched=true
      ;;
  esac
done
echo "$touched"
