#!/usr/bin/env bash
set -euo pipefail
if [ -n "${DEVELOPER_DIR:-}" ] && [ ! -d "$DEVELOPER_DIR" ]; then
  echo "não achei o Xcode em $DEVELOPER_DIR. Os que existem nesta máquina:" >&2
  ls -d /Applications/Xcode*.app >&2 || true
  exit 1
fi
xcodebuild -version
swift --version
echo "swift format $(swift format --version)"
