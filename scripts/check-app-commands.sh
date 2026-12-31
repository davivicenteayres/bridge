#!/usr/bin/env bash
set -euo pipefail
fail() {
  echo "check-app-commands: $1" >&2
  exit 1
}
[ $# -eq 1 ] || fail "uso: scripts/check-app-commands.sh PASTA_DO_BUILD (tauri/target/release/build)"
shopt -s nullglob
found=("$1"/bridge-app-*/out/allowed-commands.json)
[ ${#found[@]} -eq 1 ] || fail "esperava uma lista de comandos do Tauri em $1 e achei ${#found[@]}: o removeUnusedCommands não valeu neste build, ou a pasta tem mais de um."
says=$(tr -d '[:space:]' <"${found[0]}")
case $says in
  '{"commands":[],"has_app_acl":false}') ;;
  *'"has_app_acl":false'*) fail "a janela ganhou permissão para comandos de plugin: $says" ;;
  *) fail "o Tauri passou a tirar comandos do próprio app, porque há uma lista de permissões dele: $says" ;;
esac
echo "check-app-commands: o Tauri tirou só comandos dele. Os da Bridge ficaram todos."
