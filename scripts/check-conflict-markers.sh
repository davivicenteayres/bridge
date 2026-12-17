#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

found=$(git grep -nE '^(<<<<<<<|>>>>>>>)( |$)' -- . || true)
if [ -n "$found" ]; then
    echo "check-conflict-markers: sobrou marca de conflito de um merge:"
    echo "$found"
    exit 1
fi
echo "check-conflict-markers: nenhuma marca de conflito"
