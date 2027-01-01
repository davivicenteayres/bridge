#!/usr/bin/env bash
set -euo pipefail
needs=${NEEDS:-}
always="changes static"
optional="mac tauri-build tauri-checks tauri-login tauri-smoke tauri-update tauri-weigh prints host host-mac"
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
said() {
  jq -r --arg what "$1" '.changes.outputs[$what] // ""' <<<"$needs"
}
decided=$(said tauri)
for job in $optional; do
  result=$(jq -r --arg job "$job" '.[$job].result' <<<"$needs")
  area=tauri
  [ "$job" != mac ] || area=mac
  case $result in
    success) ;;
    skipped)
      if [ "$(jq -r '.changes.result' <<<"$needs")" != "success" ] || [ "$(said "$area")" != "false" ]; then
        echo "ci-ok: $job foi pulado sem o 'changes' ter dito que não precisa ($area: '$(said "$area")')." >&2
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
    [ "$job" != mac ] || continue
    if [ "$(jq -r --arg job "$job" '.[$job].result' <<<"$needs")" != "success" ]; then
      echo "ci-ok: o PR mexe no tauri e o job $job não passou." >&2
      bad=1
    fi
  done
fi
[ "$bad" -eq 0 ] || exit 1
echo "ci-ok: todos os jobs passaram (o mac: $(jq -r '.mac.result' <<<"$needs"); os do tauri: $(jq -r '."tauri-build".result' <<<"$needs"))."
