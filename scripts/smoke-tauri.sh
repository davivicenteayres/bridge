#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
seconds=${1:-10}
bin="tauri/target/release/bundle/macos/Bridge.app/Contents/MacOS/bridge"
shots="tauri/target/smoke"
if [ ! -x "$bin" ]; then
  echo "não achei $bin. Monte antes: (cd tauri && bun run tauri build --bundles app)" >&2
  exit 1
fi
mkdir -p "$shots"
log=$(mktemp -t bridge-tauri-smoke)
"$bin" >"$log" 2>&1 &
pid=$!
trap 'kill -9 "$pid" 2>/dev/null || true; rm -f "$log"' EXIT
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
screencapture -x "$shots/bridge-macos.png" 2>/dev/null || echo "sem imagem da tela nesta máquina."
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
echo "a Bridge em Tauri abriu, ficou de pé ${seconds} s e fechou (pid $pid)."
