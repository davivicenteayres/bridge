#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../tauri"
tests=$(cargo test -p bridge-host --lib --locked --no-run --message-format=json | python3 -c '
import json, sys
made = [json.loads(line) for line in sys.stdin if line.startswith("{")]
print(next(it["executable"] for it in made if it.get("executable") and it["target"]["name"] == "bridge_host" and it["profile"]["test"]))')
repo=$(cd .. && pwd)
docker run --rm -v "$tests:/host-tests:ro" -v "$repo:$repo:ro" ubuntu:24.04 bash -euc '
  apt-get update -qq && apt-get install -y -qq --no-install-recommends git >/dev/null
  git --version
  git --version | grep -q " 2\.43\." || { echo "test-old-git: o git desta imagem devia ser o 2.43" >&2; exit 1; }
  export GIT_AUTHOR_NAME=dev GIT_AUTHOR_EMAIL=dev@example.invalid GIT_COMMITTER_NAME=dev GIT_COMMITTER_EMAIL=dev@example.invalid
  /host-tests code::
  [ "$(/host-tests code:: --list | grep -c ": test$")" -gt 20 ]'
echo "test-old-git: o código que chega é conferido também no git 2.43."
