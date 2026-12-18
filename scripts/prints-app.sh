#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
bin="build/Bridge.app/Contents/MacOS/KiwiBridge"
shots="build/prints"
sha=${SMOKE_SHA:-$(git rev-parse HEAD)}
if ! [[ $sha =~ ^[0-9a-f]{7,40}$ ]]; then
  echo "prints-app: SMOKE_SHA devia ser um sha do git, e é '$sha'." >&2
  exit 1
fi
sha=${sha:0:7}
if [ ! -x "$bin" ]; then
  echo "prints-app: não achei $bin. Monte antes: scripts/build-app.sh release" >&2
  exit 1
fi
rm -rf "$shots"
mkdir -p "$shots"
log=$(mktemp -t kiwibridge-prints)
pid=
trap 'if [ -n "$pid" ]; then kill -9 "$pid" 2>/dev/null || true; fi; rm -f "$log"' EXIT
for theme in light dark; do
  for section in agents bridge presets requests history settings; do
    "$bin" --demo --section "$section" "--demo-$theme" >"$log" 2>&1 &
    pid=$!
    sleep 5
    if ! kill -0 "$pid" 2>/dev/null; then
      echo "prints-app: o app fechou sozinho na aba $section ($theme). O que ele escreveu:" >&2
      cat "$log" >&2
      exit 1
    fi
    shot="$shots/bridge-mac-$section-$theme-$sha.png"
    if ! screencapture -x "$shot" || [ ! -s "$shot" ]; then
      echo "prints-app: o screencapture não gravou $shot (falta a permissão de gravar a tela no runner?)." >&2
      exit 1
    fi
    kill "$pid"
    for ((i = 0; i < 50; i++)); do
      kill -0 "$pid" 2>/dev/null || break
      sleep 0.1
    done
    kill -9 "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    pid=
  done
done
echo "prints-app: $(find "$shots" -name "*.png" | wc -l | tr -d ' ') prints da Bridge do Mac em $shots, de cada aba, no claro e no escuro."
