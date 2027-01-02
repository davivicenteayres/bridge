#!/usr/bin/env bash
set -euo pipefail
app="$PWD/build/app.noindex/Bridge.app"; out="$PWD/film"; work=$(mktemp -d); mkdir -p "$out"
swiftc scripts/zz-screen.swift -o "$work/screen" && "$work/screen"
swiftc -O scripts/film-mac.swift -o "$work/film"
defaults write com.apple.dock autohide -bool true; killall Dock || true
sleep 3
failed=0
for take in $TAKES; do for language in en pt; do for motion in inteiro reduzido; do
  name="$language-$motion-$take"; more=(); [ "$motion" = inteiro ] || more=(--demo-motion reduzido)
  open -n --env BRIDGE_LANGUAGE=$language "$app" --args --demo --demo-dark --section bridge --demo-computer film ${more[@]+"${more[@]}"}
  sleep 6; pid=$(pgrep -n -x KiwiBridge)
  "$work/film" "$pid" scripts/film-mac.json "$language" place - | tee "$out/$name.place"
  sleep 1; screencapture -x "$out/$name.png"
  ffmpeg -hide_banner -loglevel info -f avfoundation -framerate 60 -capture_cursor 1 -i "Capture screen 0" -t 90 -c:v h264_videotoolbox -b:v 40M "$out/$name.mov" < /dev/null 2> "$out/$name.log" &
  tape=$!
  sleep 3
  "$work/film" "$pid" scripts/film-mac.json "$language" film "$out/$name.json" || { failed=1; echo "film-mac: $name parou."; screencapture -x "$out/$name-failed.png"; }
  kill -INT "$tape"; wait "$tape" || true
  grep -m1 'start:' "$out/$name.log" || true
  pkill -9 -x KiwiBridge || true; sleep 1
done; done; done
exit $failed
