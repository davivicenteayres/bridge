#!/usr/bin/env bash
set -euo pipefail
needs=${NEEDS:-}
always="changes static"
optional="mac mac-prints mac-english tauri-build tauri-buttons tauri-checks tauri-commands tauri-english tauri-login tauri-smoke tauri-update tauri-weigh prints host host-mac"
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
  case $job in mac | mac-prints) area=mac ;; mac-english) area=english ;; host-mac) area=host-mac ;; esac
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
    case $job in mac | mac-prints | mac-english) continue ;; esac
    if [ "$job" = host-mac ] && [ "$(said host-mac)" = false ] && [ "$(said mac)" = false ]; then continue; fi
    if [ "$(jq -r --arg job "$job" '.[$job].result' <<<"$needs")" != "success" ]; then
      echo "ci-ok: o PR mexe no tauri e o job $job não passou." >&2
      bad=1
    fi
  done
fi
[ "$bad" -eq 0 ] || exit 1
echo "ci-ok: todos os jobs passaram (o mac: $(jq -r '.mac.result' <<<"$needs"); o host / mac: $(jq -r '."host-mac".result' <<<"$needs"); os do tauri: $(jq -r '."tauri-build".result' <<<"$needs"))."
