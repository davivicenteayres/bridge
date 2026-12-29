#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
app="build/Bridge.app"
bin="$app/Contents/MacOS/KiwiBridge"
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
tools=$(mktemp -d -t kiwibridge-prints-tools)
pid=
trap 'if [ -n "$pid" ]; then kill -9 "$pid" 2>/dev/null || true; fi; rm -f "$log"; rm -rf "$tools"' EXIT
swiftc -O scripts/window-fits.swift -o "$tools/window-fits"
shoot() {
  section=$1
  theme=$2
  name=$3
  shift 3
  extra=${*:+ $*}
  open -n --stdout "$log" --stderr "$log" "$app" --args --demo --section "$section" "--demo-$theme" "$@"
  pid=
  for ((i = 0; i < 50; i++)); do
    pid=$(pgrep -n -f "Contents/MacOS/KiwiBridge --demo --section $section --demo-$theme$extra" || true)
    [ -n "$pid" ] && break
    sleep 0.1
  done
  if [ -z "$pid" ]; then
    echo "prints-app: o app não abriu na aba $section ($theme$extra) em 5 s. O que ele escreveu:" >&2
    cat "$log" >&2
    exit 1
  fi
  sleep 5
  if ! kill -0 "$pid" 2>/dev/null; then
    echo "prints-app: o app fechou sozinho na aba $section ($theme$extra). O que ele escreveu:" >&2
    cat "$log" >&2
    exit 1
  fi
  front=$(lsappinfo info -only pid "$(lsappinfo front)" | tr -dc '0-9')
  if [ "$front" != "$pid" ]; then
    echo "prints-app: na aba $section ($theme$extra), a Bridge (pid $pid) devia ser o app da frente, e é o pid ${front:-nenhum}. Atrás, o macOS apaga os controles da janela." >&2
    exit 1
  fi
  if ! fits=$("$tools/window-fits" "$pid" 2>&1); then
    echo "prints-app: na aba $section ($theme$extra), $fits O print sairia cortado." >&2
    exit 1
  fi
  shot="$shots/$name"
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
}

shoot agents light "bridge-mac-new-agent-mac-$sha.png" --demo-new-agent mac
cat "$log"
shoot agents light "bridge-mac-new-agent-list-mac-$sha.png" --demo-new-agent mac --demo-folder-list
cat "$log"
shoot agents light "bridge-mac-new-agent-list-windows-$sha.png" --demo-new-agent windows --demo-folder-list
cat "$log"
shoot agents dark "bridge-mac-new-agent-list-dark-$sha.png" --demo-new-agent mac --demo-folder-list
shoot settings light "bridge-mac-default-folder-$sha.png" --demo-scroll-to default-folder
shoot settings dark "bridge-mac-default-folder-dark-$sha.png" --demo-scroll-to default-folder
