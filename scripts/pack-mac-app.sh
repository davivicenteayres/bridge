#!/usr/bin/env bash
set -euo pipefail
whole=
cd "$(dirname "$0")/.."
out=${1:?pack-mac-app.sh PASTA}
app=build/app.noindex/Bridge.app
signer=${BRIDGE_SIGN_IDENTITY:-}
notary=${BRIDGE_NOTARY_PROFILE:-}
[ -x "$app/Contents/MacOS/KiwiBridge" ] || { echo "pack-mac-app: não achei $app. Monte antes: scripts/build-app.sh release" >&2; exit 1; }
[ -n "$signer" ] && [ -n "$notary" ] || [ -z "$signer$notary" ] || { echo "pack-mac-app: BRIDGE_SIGN_IDENTITY e BRIDGE_NOTARY_PROFILE vão sempre juntos" >&2; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "${work:?}"; [ -n "$whole" ] || exit 1' EXIT
approved_by_apple() {
  xcrun notarytool submit "$1" --keychain-profile "$notary" --wait
}
if [ -n "$signer" ]; then
  codesign --force --options runtime --timestamp --sign "$signer" --identifier com.kiwiinit.kiwibridge.host "$app/Contents/MacOS/bridge-host"
  codesign --force --options runtime --timestamp --sign "$signer" --entitlements Resources/Bridge.entitlements "$app"
  ditto -c -k --keepParent "$app" "$work/to-apple.zip"
  approved_by_apple "$work/to-apple.zip"
  xcrun stapler staple "$app"
fi
codesign --verify --deep --strict "$app"
version=$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")
[ "$version" = "$(scripts/version.sh)" ] || { echo "pack-mac-app: o app diz $version, e este commit é $(scripts/version.sh)" >&2; exit 1; }
mkdir -p "$out"
name="Bridge_$version.app.zip"
ditto -c -k --keepParent "$app" "$out/$name"
disk="Bridge_$version.dmg"
mkdir "$work/disk"
ditto "$app" "$work/disk/Bridge.app"
ln -s /Applications "$work/disk/Applications"
python3 scripts/dmg-window.py "$work/disk/.DS_Store"
hdiutil create -quiet -ov -volname Bridge -fs APFS -format ULFO -srcfolder "$work/disk" "$out/$disk"
if [ -n "$signer" ]; then
  codesign --force --timestamp --sign "$signer" "$out/$disk"
  approved_by_apple "$out/$disk"
  xcrun stapler staple "$out/$disk"
else
  cp Resources/open-on-mac.md "$out/"
fi
cd "$out"
for made in "$name" "$disk"; do
  shasum -a 256 "$made" | tee "$made.sha256"
done
whole=yes
