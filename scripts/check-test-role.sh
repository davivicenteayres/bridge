#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../tauri"
mark="KB_TEST_THIS_LINUX_CONTROLS"
gone="KB_TEST_LONG_GONE"
keys="versão de testes: as chaves vêm da Bridge"
afar="prova: os pedidos de chave saem por uma pasta"
always="argumento desconhecido."
fail() {
  echo "check-test-role: $1" >&2
  exit 1
}
has() { grep -qaF "$1" "$2"; }
case "${1:-}" in
  linux)
    shipped=target/release/bridge-host
    [ -f target/debug/bridge-host ] || fail "não achei a versão de testes. Monte antes: cargo build -p bridge-host"
    has "$gone" target/debug/bridge-host || fail "a versão de testes devia ter a variável da espera longa, e não tem."
    has "$mark" target/debug/bridge-host || fail "a versão de testes devia ter a marca, e não tem: a procura não prova nada."
    ;;
  windows) shipped=target/release/bridge-host.exe ;;
  proof)
    has "$keys" target/debug/bridge-host.exe || fail "o programa da prova devia dizer que as chaves vêm da Bridge, e não diz: a procura não prova nada."
    has "$afar" target/debug/keys-from-afar.exe || fail "o programa que leva os pedidos de chave à prova devia dizê-lo, e não diz: a procura não prova nada."
    echo "check-test-role: o programa da prova tem a marca que o outro não pode ter."
    exit 0
    ;;
  *) fail "uso: scripts/check-test-role.sh linux|windows|proof" ;;
esac
[ -f "$shipped" ] || fail "não achei $shipped. Monte antes: cargo build --release -p bridge-host"
has "$always" "$shipped" || fail "não achei no programa um texto que ele tem sempre: a procura não prova nada."
if has "$gone" "$shipped"; then fail "a variável que alonga a espera das visitas entrou no programa que se instala."; fi
if has "$mark" "$shipped"; then fail "a variável que faz um Linux controlar os outros entrou no programa que se instala."; fi
if has "$keys" "$shipped"; then fail "o programa que se instala aceita chaves de fora do chip."; fi
if [ "$1" = windows ]; then
  [ -f target/release/bridge.exe ] || fail "não achei target/release/bridge.exe."
  if has "$afar" target/release/bridge.exe; then fail "o app que se instala leva o programa que responde a pedidos de chave."; fi
  [ ! -e target/release/keys-from-afar.exe ] || fail "o programa que responde a pedidos de chave foi montado ao lado do que se instala."
fi
if has "$afar" "$shipped"; then fail "o programa que se instala é o que leva os pedidos de chave à prova."; fi
echo "check-test-role: nada do que é só dos testes entra no programa que se instala ($1)."
