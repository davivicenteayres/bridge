#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
seconds=${WEIGH_SECONDS:-60}
settle=${WEIGH_SETTLE:-15}
max_mb=${WEIGH_MAX_MB:-150}
max_cpu=${WEIGH_MAX_CPU:-1}
samples=${WEIGH_SAMPLES:-3}
case "$samples" in
  *[!0-9]* | "" | 0) echo "WEIGH_SAMPLES precisa ser um número ímpar, como 3." >&2; exit 2 ;;
esac
if ((samples % 2 == 0)); then
  echo "WEIGH_SAMPLES precisa ser um número ímpar, como 3: com par não há medida do meio." >&2
  exit 2
fi
bundle="$PWD/tauri/target/release/bundle/macos/Bridge.app"
bin="$bundle/Contents/MacOS/bridge"
work=$(mktemp -d -t bridge-weigh)
pid=""
trap '[ -n "$pid" ] && kill -9 "$pid" 2>/dev/null; rm -rf "$work"' EXIT

running_bridges() {
  pgrep -f "^$bin" | sort || true
}
measurer=${WEIGH_PROCESS:-$work/weigh}
[ -n "${WEIGH_PROCESS:-}" ] || swiftc -O scripts/weigh-process.swift -o "$work/weigh"

over=0
middle() {
  sort -g | sed -n "$(((samples + 1) / 2))p"
}
weigh() {
  local label=$1 pid=$2 needs_page=${3:-} all="" numbers mb cpu processes peak draws n
  for ((n = 1; n <= samples; n++)); do
    numbers=$("$measurer" "$pid" "$seconds")
    read -r mb cpu processes peak draws <<<"$numbers"
    echo "$label, medida $n de $samples: ${mb} MB (pico ${peak} MB) e ${cpu}% de CPU de média em ${seconds} s, somando ${processes} processos."
    if [ -n "$needs_page" ] && [ "$draws" != 1 ]; then
      echo "  a medida $n não achou o com.apple.WebKit.WebContent, o processo que desenha a página: a soma não vale." >&2
      over=1
    fi
    all+="$mb $cpu $processes $peak"$'\n'
  done
  mb=$(cut -d' ' -f1 <<<"${all%$'\n'}" | middle)
  cpu=$(cut -d' ' -f2 <<<"${all%$'\n'}" | middle)
  processes=$(cut -d' ' -f3 <<<"${all%$'\n'}" | sort -g | tail -1)
  peak=$(cut -d' ' -f4 <<<"${all%$'\n'}" | sort -g | tail -1)
  echo "$label: pico de ${peak} MB, o maior das $samples medidas, e ${cpu}% de CPU de média em ${seconds} s, a mediana delas (${mb} MB de média), somando ${processes} processos (teto: ${max_mb} MB no pico e ${max_cpu}% de CPU)."
  if awk -v peak="$peak" -v cpu="$cpu" -v max_mb="$max_mb" -v max_cpu="$max_cpu" 'BEGIN { exit !(peak > max_mb || cpu > max_cpu) }'; then
    echo "  passou do teto." >&2
    over=1
  fi
}

if [ "${1:-}" = "--running" ]; then
  [ -n "${2:-}" ] || { echo "uso: scripts/weigh-tauri.sh --running PID" >&2; exit 2; }
  weigh "a Bridge (pid $2)" "$2"
  exit "$over"
fi

if [ ! -x "$bin" ]; then
  echo "não achei $bin. Monte antes: (cd tauri && bun run tauri build --bundles app)" >&2
  exit 1
fi
for sessions in 0 5; do
  before=$(running_bridges)
  open -n --stdout "$work/app.log" --stderr "$work/app.log" "$bundle" --args --demo --demo-sessions "$sessions"
  for ((i = 0; i < 50; i++)); do
    sleep 0.2
    pid=$(comm -13 <(echo "$before") <(running_bridges) | head -1)
    [ -z "$pid" ] || break
  done
  if [ -z "$pid" ]; then
    echo "a demonstração com $sessions sessões não abriu. O que ela escreveu:" >&2
    cat "$work/app.log" >&2
    exit 1
  fi
  sleep "$settle"
  if ! kill -0 "$pid" 2>/dev/null; then
    echo "a demonstração com $sessions sessões fechou sozinha. O que ela escreveu:" >&2
    cat "$work/app.log" >&2
    exit 1
  fi
  weigh "demonstração com $sessions sessões" "$pid" needs-page
  kill "$pid"
  for ((i = 0; i < 50; i++)); do
    kill -0 "$pid" 2>/dev/null || break
    sleep 0.1
  done
  pid=""
done
exit "$over"
