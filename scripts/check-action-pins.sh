#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
root=${1:-.github}
pinned='^[A-Za-z0-9_.-]+/[A-Za-z0-9_./-]+@[0-9a-f]{40}[[:space:]]+#[[:space:]]*v[0-9][A-Za-z0-9.+-]*$'
files=0
bad=0
while IFS= read -r file; do
  files=$((files + 1))
  n=0
  while IFS= read -r line || [ -n "$line" ]; do
    n=$((n + 1))
    [[ $line =~ ^[[:space:]]*(-[[:space:]]+)?uses:[[:space:]]*(.*)$ ]] || continue
    ref=${BASH_REMATCH[2]}
    ref=${ref%"${ref##*[![:space:]]}"}
    case $ref in ./*) continue ;; esac
    if ! [[ $ref =~ $pinned ]]; then
      echo "$file:$n: '$ref' não está fixada num commit. Escreva dono/repo@<sha de 40 letras> # vN"
      bad=$((bad + 1))
    fi
  done <"$file"
done < <(find "$root" -type f \( -name '*.yml' -o -name '*.yaml' \) | sort)
if [ "$files" -eq 0 ]; then
  echo "nenhum workflow em $root" >&2
  exit 1
fi
if [ "$bad" -gt 0 ]; then
  echo "$bad referência(s) de Action sem commit fixo." >&2
  exit 1
fi
echo "toda Action dos $files arquivo(s) de $root está fixada num commit."
