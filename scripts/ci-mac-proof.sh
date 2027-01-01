#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'USAGE'
usage: ci-mac-proof.sh COMMIT [LIMIT]

Walks back from COMMIT by first parent, up to LIMIT commits (20), and prints
the first one whose exact tree passed mac / tests and app and mac / prints:

  <commit> <run id> <sha the prints of that run carry>

The proof is the artifact mac-tree-<tree>, that mac / prints leaves only when
every step passed, of it and of mac / tests and app. One from a fork does not count. Needs GH_TOKEN and
GITHUB_REPOSITORY.

Exit: 0 found; 1 none, or GitHub did not answer; 2 bad usage.
USAGE
}

case ${1:-} in
  -h | --help) usage; exit 0 ;;
  "") usage >&2; exit 2 ;;
esac
limit=${2:-20}
if ! [[ $limit =~ ^[0-9]+$ ]] || ! commits=$(git rev-list --first-parent -n "$limit" "$1" -- 2>/dev/null); then
  usage >&2
  exit 2
fi
while IFS= read -r commit; do
  tree=$(git rev-parse "$commit^{tree}")
  if ! answer=$(gh api "repos/$GITHUB_REPOSITORY/actions/artifacts?name=mac-tree-$tree&per_page=100"); then
    echo "ci-mac-proof: o GitHub não respondeu sobre o $commit." >&2
    exit 1
  fi
  found=$(jq -r --arg name "mac-tree-$tree" '[.artifacts[]
    | select(.name == $name and .expired == false)
    | .workflow_run
    | select(.repository_id != null and .head_repository_id == .repository_id)
  ][0] // empty | "\(.id) \(.head_sha)"' <<<"$answer")
  if [ -n "$found" ]; then
    echo "$commit $found"
    exit 0
  fi
done <<<"$commits"
exit 1
