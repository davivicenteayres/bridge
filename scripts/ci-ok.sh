#!/usr/bin/env bash
set -euo pipefail
needs=${NEEDS:-}
always="changes mac static"
optional="tauri-build tauri-checks tauri-smoke tauri-weigh tauri-trace prints"
if ! names=$(jq -r 'keys | join(" ")' <<<"$needs" 2>/dev/null); then
  echo "ci-ok: não entendi a lista de jobs." >&2
  exit 1
fi
expected=$(tr ' ' '\n' <<<"$always $optional" | sort | tr '\n' ' ' | sed 's/ $//')
if [ "$names" != "$expected" ]; then
  echo "ci-ok: esperava os jobs [$expected] e vieram [$names]." >&2
  exit 1
fi
bad=0
for job in $always; do
  result=$(jq -r --arg job "$job" '.[$job].result' <<<"$needs")
  if [ "$result" != "success" ]; then
    echo "ci-ok: $job: $result" >&2
    bad=1
  fi
done
decided=$(jq -r '.changes.outputs.tauri // ""' <<<"$needs")
for job in $optional; do
  result=$(jq -r --arg job "$job" '.[$job].result' <<<"$needs")
  case $result in
    success) ;;
    skipped)
      if [ "$(jq -r '.changes.result' <<<"$needs")" != "success" ] || [ "$decided" != "false" ]; then
        echo "ci-ok: $job foi pulado sem o 'changes' ter dito que o PR não mexe no tauri (disse '$decided')." >&2
        bad=1
      fi
      ;;
    *)
      echo "ci-ok: $job: $result" >&2
      bad=1
      ;;
  esac
done
if [ "$decided" = "true" ]; then
  for job in $optional; do
    if [ "$(jq -r --arg job "$job" '.[$job].result' <<<"$needs")" != "success" ]; then
      echo "ci-ok: o PR mexe no tauri e o job $job não passou." >&2
      bad=1
    fi
  done
fi
[ "$bad" -eq 0 ] || exit 1
echo "ci-ok: todos os jobs passaram (os do tauri: $(jq -r '."tauri-build".result' <<<"$needs"))."
