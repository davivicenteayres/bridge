#!/usr/bin/env bash
set -euo pipefail
cd "${1:-$(dirname "$0")/..}"
invented="ana dev developer devtest kb-person kiwibuild list.txt model.rs nome o outra shared sharedstuff sharedx x"
files=$(git ls-files)
[ -n "$files" ] || { echo "check-private-paths: o git não deu nenhum arquivo; nada foi conferido." >&2; exit 2; }
bad=$(grep -E '(^|/)__pycache__/|\.py[co]$' <<<"$files" | sed 's/$/: é um arquivo compilado do Python/' || true)
status=0
paths=$(LC_ALL=C git grep --cached -aoiE '[/\\]Users[/\\]+[A-Za-z0-9_][A-Za-z0-9._-]*') || status=$?
[ "$status" -le 1 ] || { echo "check-private-paths: o git não respondeu; nada foi conferido." >&2; exit 2; }
while IFS= read -r line; do
  [ -n "$line" ] || continue
  name=$(sed -E 's/.*[/\\]//; s/[.-]+$//' <<<"$line" | tr '[:upper:]' '[:lower:]')
  case " $invented " in *" $name "*) continue ;; esac
  bad+=$'\n'"${line%%:*}: tem o caminho da pasta de uma conta que não é inventada"
done <<<"$paths"
bad=$(sed '/^$/d' <<<"$bad" | sort -u)
if [ -n "$bad" ]; then
  sed 's/^/  - /' <<<"$bad" >&2
  echo "check-private-paths: o repositório é público. Nos exemplos, usa uma destas contas: $invented." >&2
  exit 1
fi
echo "check-private-paths: nenhum arquivo compilado do Python, nem o caminho de uma conta verdadeira."
