#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

status=0
found=$(git grep -I -nE '^(<<<<<<<|>>>>>>>)( |$)' -- .) || status=$?
if [ "$status" -eq 1 ]; then
    echo "check-conflict-markers: nenhuma marca de conflito"
    exit 0
fi
if [ "$status" -ne 0 ]; then
    echo "check-conflict-markers: o git grep falhou (saída $status)"
    exit 2
fi
echo "check-conflict-markers: sobrou marca de conflito de um merge:"
echo "$found"
exit 1
