#!/usr/bin/env bash
set -euo pipefail
cp scripts/ensaio-rele.py "${RUNNER_TEMP:?}/rele.py"
mkdir -p dois
rustup toolchain install --no-self-update >/dev/null 2>&1 || true
for it in "antes:$BEFORE" "depois:$AFTER"; do
  git checkout -q -f "${it#*:}"
  python "$RUNNER_TEMP/rele.py"
  (cd tauri && rustup toolchain install >/dev/null && cargo build --release --locked -p bridge-host --bins)
  end=""; [ -f tauri/target/release/bridge-host.exe ] && end=.exe
  cp "tauri/target/release/bridge-host$end" "dois/${it%%:*}$end"
  git checkout -q -f .
done
git checkout -q -f "$GITHUB_SHA"
ls -l dois
