#!/usr/bin/env bash
set -euo pipefail
name=$1
for _ in $(seq 1 120); do
  rm -rf "recebido/$name"
  if gh run download "$GITHUB_RUN_ID" -R "$GITHUB_REPOSITORY" -n "$name" -D "recebido/$name" 2>/dev/null; then
    echo "chegou: $name"
    exit 0
  fi
  sleep 5
done
echo "o artefato $name não chegou em 10 min" >&2
exit 1
