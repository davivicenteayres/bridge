#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:?pack-mac-app.sh PASTA}
app=build/app.noindex/Bridge.app
[ -x "$app/Contents/MacOS/KiwiBridge" ] || { echo "pack-mac-app: não achei $app. Monte antes: scripts/build-app.sh release" >&2; exit 1; }
codesign --verify --deep --strict "$app"
version=$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")
[ "$version" = "$(scripts/version.sh)" ] || { echo "pack-mac-app: o app diz $version, e este commit é $(scripts/version.sh)" >&2; exit 1; }
mkdir -p "$out"
name="Bridge_$version.app.zip"
ditto -c -k --keepParent "$app" "$out/$name"
(cd "$out" && shasum -a 256 "$name" | tee "$name.sha256")
