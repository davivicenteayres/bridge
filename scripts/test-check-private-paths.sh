#!/usr/bin/env bash
set -euo pipefail
whole=
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "${work:?}"; [ -n "$whole" ] || exit 1' EXIT
broken=0
users="Users"
check() {
  local wants=$1 what=$2 file=$3 inside=$4 repo
  repo=$(mktemp -d "$work/repo.XXXXXX")
  git -C "$repo" init -q
  mkdir -p "$(dirname "$repo/$file")"
  printf '%b' "$inside" >"$repo/$file"
  git -C "$repo" add -f .
  local said
  if said=$(scripts/check-private-paths.sh "$repo" 2>&1); then said="passa"; fi
  [[ $said == *"$wants"* ]] || { echo "  - $what: devia dizer '$wants' e disse '$said'" >&2; broken=$((broken + 1)); }
  [[ $said != *alguem* ]] || { echo "  - $what: o log não pode repetir o nome da conta" >&2; broken=$((broken + 1)); }
}
check passa "uma conta inventada" a.txt "/$users/dev/code\n"
check passa "a pasta de todos" a.txt "/$users/Shared/x\n"
check passa "uma conta inventada do Windows, com maiúsculas" a.json "C:\\\\\\\\$users\\\\\\\\Outra\\\\\\\\x\n"
check "a.txt: tem o caminho" "uma conta verdadeira do Mac" a.txt "/$users/alguem/code\n"
check "a.txt: tem o caminho" "uma conta verdadeira do Windows" a.txt "C:\\\\$users\\\\alguem\\\\code\n"
check "a.json: tem o caminho" "a mesma dentro de um JSON" a.json "C:\\\\\\\\$users\\\\\\\\alguem\n"
check "a.bin: tem o caminho" "dentro de um binário" a.bin "\0\0001\0377/$users/alguem/code\0"
check "x/__pycache__/a.bin: é um arquivo compilado" "a pasta do Python" x/__pycache__/a.bin "nada\n"
check "a.pyc: é um arquivo compilado" "um .pyc solto" a.pyc "nada\n"
[ "$broken" = 0 ] || { echo "test-check-private-paths: $broken caso(s) errado(s)." >&2; exit 1; }
echo "test-check-private-paths: acusa o compilado e o caminho de uma conta verdadeira, também em binários, sem repetir o nome."
whole=yes
