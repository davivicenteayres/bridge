#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
CONFIG=${1:-release}
case $CONFIG in
  release) PROFILE=release ;;
  debug) PROFILE=dev ;;
  *) echo "build-app: não conheço a configuração $CONFIG." >&2; exit 1 ;;
esac
KB_VERSION=$(scripts/version.sh)
export KB_VERSION
(cd tauri && PATH="$PATH:$HOME/.cargo/bin" cargo build --profile "$PROFILE" --locked -p bridge-host --bin bridge-host)
swift build -c "$CONFIG" --product KiwiBridge
BIN=$(swift build -c "$CONFIG" --show-bin-path)/KiwiBridge
APP="build/app.noindex/Bridge.app"
rm -rf "$APP" build/Bridge.app "build/Kiwi Bridge.app"
mkdir -p build
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/KiwiBridge"
cp "tauri/target/$CONFIG/bridge-host" "$APP/Contents/MacOS/bridge-host"
xcrun actool Resources/AppIcon.icon --compile "$APP/Contents/Resources" --platform macosx \
  --minimum-deployment-target 26.0 --app-icon AppIcon \
  --output-partial-info-plist build/actool-partial.plist >/dev/null
cp Resources/menubar.png Resources/menubar@2x.png Resources/demo-story.json Resources/themes.json Resources/text-sizes.json Resources/first-open.json "$APP/Contents/Resources/"
mkdir "$APP/Contents/Resources/words"
cp Resources/words/host.json "$APP/Contents/Resources/words/"
[ -s "$APP/Contents/Resources/demo-story.json" ] || { echo "build-app: a história da demonstração não entrou no .app" >&2; exit 1; }
[ -s "$APP/Contents/Resources/themes.json" ] || { echo "build-app: os temas não entraram no .app" >&2; exit 1; }
[ -s "$APP/Contents/Resources/text-sizes.json" ] || { echo "build-app: os tamanhos do texto não entraram no .app" >&2; exit 1; }
[ -s "$APP/Contents/Resources/words/host.json" ] || { echo "build-app: as frases dos outros computadores não entraram no .app" >&2; exit 1; }
[ -s "$APP/Contents/Resources/first-open.json" ] || { echo "build-app: as cores da primeira abertura não entraram no .app" >&2; exit 1; }
allow() { plutil -extract "toTerminalOnMac.allow.$1" raw -o - Resources/words/terminal.json; }
for spoken in en:en pt:pt-BR; do
  mkdir "$APP/Contents/Resources/${spoken#*:}.lproj"
  printf '"NSAppleEventsUsageDescription" = "%s";\n' "$(allow "${spoken%%:*}")" >"$APP/Contents/Resources/${spoken#*:}.lproj/InfoPlist.strings"
  plutil -lint "$APP/Contents/Resources/${spoken#*:}.lproj/InfoPlist.strings" >/dev/null
done
ACCOUNTS=${KIWIBRIDGE_ACCOUNTS:-}
case $ACCOUNTS in *[!a-z0-9.:/-]*) echo "build-app: KIWIBRIDGE_ACCOUNTS tem de ser https://servidor" >&2; exit 1 ;; esac
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>com.kiwiinit.kiwibridge</string>
  ${ACCOUNTS:+<key>KBAccounts</key><string>$ACCOUNTS</string>}
  <key>CFBundleName</key><string>Bridge</string>
  <key>CFBundleDisplayName</key><string>Bridge</string>
  <key>CFBundleExecutable</key><string>KiwiBridge</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$KB_VERSION</string>
  <key>CFBundleVersion</key><string>${KB_VERSION#0.}</string>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>LSMinimumSystemVersion</key><string>26.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundleIconName</key><string>AppIcon</string>
  <key>NSAppleEventsUsageDescription</key><string>$(allow en)</string>
</dict>
</plist>
PLIST
codesign --force --sign - --identifier com.kiwiinit.kiwibridge.host "$APP/Contents/MacOS/bridge-host" >/dev/null
codesign --force --sign - "$APP" >/dev/null
codesign --verify --deep --strict "$APP"
echo "$APP"
