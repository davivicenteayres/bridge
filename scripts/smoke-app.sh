#!/usr/bin/env bash
set -euo pipefail
whole=
cd "$(dirname "$0")/.."
seconds=${1:-10}
scripts/build-app.sh release
bin="build/app.noindex/Bridge.app/Contents/MacOS/KiwiBridge"
home=$(mktemp -d -t kiwibridge-home)
told=$(HOME="$home" build/app.noindex/Bridge.app/Contents/MacOS/bridge-host </dev/null 2>&1) || { echo "o bridge-host do app não correu: $told" >&2; exit 1; }
rmdir "$home"
[[ $told == *"sem ponte"* ]] || { echo "sem lista, o bridge-host do app devia dizer que não há ponte, e disse: $told" >&2; exit 1; }
log=$(mktemp -t kiwibridge-smoke)
"$bin" --demo >"$log" 2>&1 &
pid=$!
trap 'kill -9 "$pid" 2>/dev/null || true; rm -f "$log"; [ -n "$whole" ] || exit 1' EXIT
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
echo "o app abriu no --demo, ficou de pé ${seconds} s e fechou (pid $pid)."
whole=yes
