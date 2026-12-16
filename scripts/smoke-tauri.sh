#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
seconds=${1:-10}
bin="tauri/target/release/bundle/macos/Bridge.app/Contents/MacOS/bridge"
shots="tauri/target/smoke"
wanted="Você está no Mac."
if [ ! -x "$bin" ]; then
  echo "não achei $bin. Monte antes: (cd tauri && bun run tauri build --bundles app)" >&2
  exit 1
fi
mkdir -p "$shots"
log=$(mktemp -t bridge-tauri-smoke)
"$bin" >"$log" 2>&1 &
pid=$!
trap 'kill -9 "$pid" 2>/dev/null || true; rm -f "$log"' EXIT

window_script() {
  osascript - "$pid" "$1" <<'APPLESCRIPT'
on run argv
  set thePid to (item 1 of argv) as integer
  set everything to (item 2 of argv) is "all"
  set out to ""
  tell application "System Events"
    set theProcess to first process whose unix id is thePid
    repeat with element in (entire contents of window 1 of theProcess)
      set theRole to ""
      set theValue to ""
      try
        set theRole to (role of element) as text
      end try
      try
        set theValue to (value of element) as text
      end try
      if everything then
        set out to out & theRole & " | " & theValue & linefeed
      else if theRole is "AXStaticText" then
        set out to out & theValue & linefeed
      end if
    end repeat
  end tell
  return out
end run
APPLESCRIPT
}

read_window() { window_script texts; }

for ((i = 1; i <= seconds; i++)); do
  sleep 1
  if ! kill -0 "$pid" 2>/dev/null; then
    code=0
    wait "$pid" || code=$?
    echo "o app fechou sozinho em ${i} s (saída $code). O que ele escreveu:" >&2
    cat "$log" >&2
    exit 1
  fi
done
texts=""
for ((i = 0; i < 20; i++)); do
  texts=$(read_window 2>&1 || true)
  if grep -qxF "$wanted" <<<"$texts"; then break; fi
  sleep 1
done
screencapture -x "$shots/bridge-macos.png" 2>/dev/null || echo "sem imagem da tela nesta máquina."
if ! grep -qxF "$wanted" <<<"$texts"; then
  echo "a janela não diz '$wanted'. O que ela diz:" >&2
  echo "$texts" >&2
  echo "Tudo o que a acessibilidade vê na janela (papel | valor):" >&2
  window_script all >&2 || true
  echo "O que o app escreveu:" >&2
  cat "$log" >&2
  echo "O que o WebKit registrou no último minuto:" >&2
  log show --last 1m --style compact --predicate 'process CONTAINS "WebKit" OR process == "bridge"' 2>/dev/null | grep -iE "refused|violat|content security|crash|fail" | tail -20 >&2 || true
  exit 1
fi
kill "$pid"
for ((i = 0; i < 50; i++)); do
  kill -0 "$pid" 2>/dev/null || break
  sleep 0.1
done
if kill -0 "$pid" 2>/dev/null; then
  echo "o app (pid $pid) não fechou em 5 s depois do pedido." >&2
  exit 1
fi
wait "$pid" 2>/dev/null || true
echo "a Bridge em Tauri abriu, ficou de pé ${seconds} s, disse '$wanted' e fechou (pid $pid)."
