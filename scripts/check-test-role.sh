#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../tauri"
mark="KB_TEST_THIS_LINUX_CONTROLS"
fail() {
  echo "check-test-role: $1" >&2
  exit 1
}
case "${1:-}" in
  linux)
    shipped=target/release/bridge-host
    [ -f target/debug/bridge-host ] || fail "não achei a versão de testes. Monte antes: cargo build -p bridge-host"
    grep -qaF "$mark" target/debug/bridge-host || fail "a versão de testes devia ter a marca, e não tem: a procura não prova nada."
    ;;
  windows) shipped=target/release/bridge-host.exe ;;
  *) fail "uso: scripts/check-test-role.sh linux|windows" ;;
esac
[ -f "$shipped" ] || fail "não achei $shipped. Monte antes: cargo build --release -p bridge-host"
if grep -qaF "$mark" "$shipped"; then fail "a variável que faz um Linux controlar os outros entrou no programa que se instala."; fi
echo "check-test-role: a variável de testes não entra no programa que se instala ($1)."
