#!/usr/bin/env bash
# Builds "Kiwi Bridge.app" in build/ from the SwiftPM target (no Xcode project needed).
#   scripts/build-app.sh [debug|release]     (default release)
set -euo pipefail
cd "$(dirname "$0")/.."
CONFIG=${1:-release}
swift build -c "$CONFIG" --product KiwiBridge
BIN=$(swift build -c "$CONFIG" --show-bin-path)/KiwiBridge
# The name the owner sees is "Kiwi Bridge" (#583); the target, module and executable keep KiwiBridge.
APP="build/Kiwi Bridge.app"
rm -rf "$APP"
mkdir -p build
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/KiwiBridge"
# App icon: the Icon Composer file (Liquid Glass layers) compiled by actool into Assets.car + AppIcon.icns.
# The layers come from scripts/make-icon.swift.
xcrun actool Resources/AppIcon.icon --compile "$APP/Contents/Resources" --platform macosx \
  --minimum-deployment-target 26.0 --app-icon AppIcon \
  --output-partial-info-plist build/actool-partial.plist >/dev/null
# Menu bar icon (template, black on clear).
cp Resources/menubar.png Resources/menubar@2x.png "$APP/Contents/Resources/"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>com.kiwiinit.kiwibridge</string>
  <key>CFBundleName</key><string>Kiwi Bridge</string>
  <key>CFBundleDisplayName</key><string>Kiwi Bridge</string>
  <key>CFBundleExecutable</key><string>KiwiBridge</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>CFBundleVersion</key><string>$(git rev-list --count HEAD 2>/dev/null || echo 1)</string>
  <key>CFBundleDevelopmentRegion</key><string>pt-BR</string>
  <key>LSMinimumSystemVersion</key><string>26.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundleIconName</key><string>AppIcon</string>
</dict>
</plist>
PLIST
codesign --force --sign - "$APP" >/dev/null
echo "$APP"
