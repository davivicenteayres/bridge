#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
from=$1
out=$2
say() {
  echo "$1"
  printf '%s\n\n' "$1" >>"${GITHUB_STEP_SUMMARY:-/dev/null}"
}
none() {
  echo "found=false" >>"${GITHUB_OUTPUT:-/dev/null}"
  say "**Sem pares Mac | Windows:** este run não pediu Mac, e $1"
  exit 0
}
proof=$("$here/ci-mac-proof.sh" "$from") || none "nenhum dos últimos commits do \`main\` tem prints do Mac guardados."
read -r commit run sha <<<"$proof"
gh run download "$run" -R "$GITHUB_REPOSITORY" -n "prints-mac-$sha" -D "$out" || none "os prints do Mac do run $run já não estão guardados."
{
  echo "found=true"
  echo "sha=$sha"
} >>"${GITHUB_OUTPUT:-/dev/null}"
say "**Os prints do Mac não são deste run:** ele não pediu Mac. São do \`${sha:0:7}\` (run $run), o mesmo conteúdo do \`${commit:0:7}\` do \`main\`."
