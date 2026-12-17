#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
seconds=${WEIGH_SECONDS:-60}
settle=${WEIGH_SETTLE:-15}
max_mb=${WEIGH_MAX_MB:-150}
max_cpu=${WEIGH_MAX_CPU:-1}
bin="tauri/target/release/bundle/macos/Bridge.app/Contents/MacOS/bridge"
work=$(mktemp -d -t bridge-weigh)
pid=""
trap '[ -n "$pid" ] && kill -9 "$pid" 2>/dev/null; rm -rf "$work"' EXIT
swiftc -O scripts/weigh-process.swift -o "$work/weigh"

over=0
judge() {
  local label=$1 numbers=$2 mb cpu processes
  read -r mb cpu processes <<<"$numbers"
  echo "$label: ${mb} MB e ${cpu}% de CPU de média em ${seconds} s, somando ${processes} processos (teto: ${max_mb} MB e ${max_cpu}%)."
  if awk -v mb="$mb" -v cpu="$cpu" -v max_mb="$max_mb" -v max_cpu="$max_cpu" 'BEGIN { exit !(mb > max_mb || cpu > max_cpu) }'; then
    echo "  passou do teto." >&2
    over=1
  fi
}

if [ "${1:-}" = "--running" ]; then
  [ -n "${2:-}" ] || { echo "uso: scripts/weigh-tauri.sh --running PID" >&2; exit 2; }
  numbers=$("$work/weigh" "$2" "$seconds")
  judge "a Bridge (pid $2)" "$numbers"
  exit "$over"
fi

if [ ! -x "$bin" ]; then
  echo "não achei $bin. Monte antes: (cd tauri && bun run tauri build --bundles app)" >&2
  exit 1
fi
for sessions in 0 5; do
  "$bin" --demo --demo-sessions "$sessions" >"$work/app.log" 2>&1 &
  pid=$!
  sleep "$settle"
  if ! kill -0 "$pid" 2>/dev/null; then
    echo "a demonstração com $sessions sessões fechou sozinha. O que ela escreveu:" >&2
    cat "$work/app.log" >&2
    exit 1
  fi
  numbers=$("$work/weigh" "$pid" "$seconds")
  judge "demonstração com $sessions sessões" "$numbers"
  kill "$pid"
  wait "$pid" 2>/dev/null || true
  pid=""
done
exit "$over"
