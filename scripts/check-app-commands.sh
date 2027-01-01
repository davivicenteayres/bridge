#!/usr/bin/env bash
set -euo pipefail
fail() {
  echo "check-app-commands: $1" >&2
  exit 1
}
[ $# -eq 1 ] || fail "uso: scripts/check-app-commands.sh PASTA_DO_BUILD (tauri/target/release/build)"
shopt -s nullglob
app=("$1"/bridge-app/*/out)
[ ${#app[@]} -gt 0 ] || fail "não achei a pasta do bridge-app em $1: o Cargo mudou os nomes, e a procura não prova nada."
cut=("$1"/tauri/*/out/allowed-commands.json)
[ ${#cut[@]} -gt 0 ] || fail "o Tauri não fez a lista do que a janela pode chamar: o removeUnusedCommands não valeu neste build."
for list in "$1"/*/*/out/allowed-commands.json; do
  says=$(tr -d '[:space:]' <"$list")
  case $says in
    '{"commands":[],"has_app_acl":false}') ;;
    *'"has_app_acl":false'*) fail "a janela ganhou permissão para comandos de plugin, em $list: $says" ;;
    *) fail "o Tauri passou a tirar comandos do próprio app, porque há uma lista de permissões dele, em $list: $says" ;;
  esac
done
echo "check-app-commands: o Tauri tirou só comandos dele. Os da Bridge ficaram todos."
