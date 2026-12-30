#!/usr/bin/env bash
set -euo pipefail
of="repos/${GITHUB_REPOSITORY:?}/actions"
kept() {
  gh api --paginate "$of/runs/${GITHUB_RUN_ID:?}/artifacts" --jq '.artifacts[] | select(.name | startswith("bridge-servidor-")) | .id'
}
ids=$(kept)
for id in $ids; do
  gh api -X DELETE "$of/artifacts/$id" >/dev/null
done
left=$(kept)
[ -z "$left" ] || { echo "drop-server-package: o pacote do servidor ainda está no ensaio" >&2; exit 1; }
echo "drop-server-package: o ensaio não guarda o pacote do servidor."
