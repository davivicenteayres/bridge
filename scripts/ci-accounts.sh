#!/usr/bin/env bash
set -euo pipefail
place=${1:-}
name='[a-z0-9]([a-z0-9-]*[a-z0-9])?'
[[ $place =~ ^https://$name(\.$name)+$ ]] || { echo "ci-accounts: o servidor escreve-se https://bridge.exemplo.com" >&2; exit 1; }
echo "KIWIBRIDGE_ACCOUNTS=$place"
