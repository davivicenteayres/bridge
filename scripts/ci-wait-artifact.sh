#!/usr/bin/env bash
set -euo pipefail
name=$1
folder=$2
for _ in $(seq 1 240); do
  rm -rf "${folder:?}/$name"
  if gh run download "$GITHUB_RUN_ID" -R "$GITHUB_REPOSITORY" -n "$name" -D "$folder/$name" 2>/dev/null; then
    echo "ci-wait-artifact: chegou $name"
    exit 0
  fi
  sleep 5
done
echo "ci-wait-artifact: $name não chegou em 20 min." >&2
exit 1
