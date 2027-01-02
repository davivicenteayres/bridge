#!/usr/bin/env bash
set -euo pipefail
fail() {
  echo "imitated-hello: $1" >&2
  exit 1
}
[ "${GITHUB_ACTIONS:-}" = true ] || fail "monta um app que assina sem o Windows Hello: só corre no CI."
[ $# = 2 ] || fail "uso: scripts/imitated-hello.sh APP_QUE_SE_ENTREGA PASTA"
shipped=$(realpath "$1")
mkdir -p "$2"
place=$(realpath "$2")
cd "$(dirname "$0")/../tauri"
file=src-tauri/src/elo.rs
mark="prova: o Windows Hello deste app é imitado"
right="Arc::new(hello::Hello)"
export RIGHT=$right WRONG="Arc::new({ eprintln!(\"$mark\"); DemoHello })"
has() { grep -qaF "$1" "$2"; }
git diff --quiet HEAD -- . || fail "há mudanças por cima do commit: não sei o que vou montar."
[ "$(grep -cF "$right" "$file")" = 1 ] || fail "a linha do Windows Hello devia estar uma vez em $file."
whole=
trap 'git checkout -q -- "$file"; [ -n "$whole" ] || exit 1' EXIT
perl -pi -e 's/\Q$ENV{RIGHT}\E/$ENV{WRONG}/' "$file"
echo "imitated-hello: a única linha trocada, só na cópia que se monta aqui:"
git --no-pager diff -U0 HEAD -- .
[ "$(git diff --numstat HEAD -- . | tr '\t' ' ')" = "1 1 tauri/$file" ] || fail "a troca devia ser de uma linha só."
bun run tauri build --no-bundle --config '{"productName":"Bridge de prova","mainBinaryName":"bridge-de-prova","identifier":"com.kiwiinit.bridge.prova"}'
mv target/release/bridge-de-prova.exe "$place/bridge-de-prova.exe"
cp "$(dirname "$shipped")/bridge-host.exe" "$place/"
has "$mark" "$place/bridge-de-prova.exe" || fail "a cópia não traz a marca: a procura não prova nada."
has "kiwibridge-elo-action-v1" "$shipped" || fail "não achei no app que se entrega um texto que ele tem sempre: a procura não prova nada."
if has "$mark" "$shipped"; then fail "o Windows Hello imitado entrou no app que se entrega."; fi
echo "imitated-hello: a cópia está em $place, e a linha trocada não está no app que se entrega."
whole=yes
