#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/.."
failed=0
needs() {
  jq -n --arg changes "$1" --arg decided "$2" --arg tauri "$3" --arg unit "${4:-success}" '{
    app: {result: "success", outputs: {}},
    changes: {result: $changes, outputs: (if $decided == "" then {} else {tauri: $decided} end)},
    static: {result: "success", outputs: {}},
    tauri: {result: $tauri, outputs: {}},
    unit: {result: $unit, outputs: {}}
  }'
}
ok() {
  local want=$1 what=$2 json=$3
  local got=passa
  NEEDS=$json scripts/ci-ok.sh >/dev/null 2>&1 || got=falha
  if [ "$got" != "$want" ]; then
    echo "  - ci-ok devia dar '$want' e deu '$got': $what"
    failed=$((failed + 1))
  fi
}
ok passa "tudo verde, o PR mexe no tauri" "$(needs success true success)"
ok passa "PR sem tauri: os jobs do tauri pulados" "$(needs success false skipped)"
ok passa "PR sem tauri, mas os jobs do tauri rodaram e passaram" "$(needs success false success)"
ok falha "o PR mexe no tauri e os jobs foram pulados" "$(needs success true skipped)"
ok falha "pulado e o changes falhou" "$(needs failure false skipped)"
ok falha "pulado e o changes foi cancelado" "$(needs cancelled "" skipped)"
ok falha "pulado e o changes não disse nada" "$(needs success "" skipped)"
ok falha "o tauri falhou" "$(needs success true failure)"
ok falha "o tauri foi cancelado" "$(needs success true cancelled)"
ok falha "o tauri falhou num PR sem tauri" "$(needs success false failure)"
ok falha "o test / unit falhou" "$(needs success false skipped failure)"
ok falha "o test / unit foi pulado" "$(needs success false skipped skipped)"
ok falha "o changes foi pulado" "$(needs skipped false skipped)"
ok falha "falta um job" "$(needs success true success | jq 'del(.unit)')"
ok falha "job a mais" "$(needs success true success | jq '.novo = {result: "success", outputs: {}}')"
ok falha "lista vazia" "{}"
ok falha "não é JSON" "isto não é json"

changed() {
  local want=$1 what=$2 files=$3
  local got
  got=$(printf '%s' "$files" | scripts/ci-tauri-changed.sh)
  if [ "$got" != "$want" ]; then
    echo "  - ci-tauri-changed devia dizer '$want' e disse '$got': $what"
    failed=$((failed + 1))
  fi
}
changed false "só Swift" $'Sources/BridgeCore/Presets.swift\nTests/BridgeCoreTests/PresetsTests.swift\nDESIGN.md\n'
changed false "nenhum arquivo" ""
changed false "pasta com nome parecido" $'docs/tauri/notas.md\nSources/tauri.swift\nscripts/smoke-app.sh\n'
changed true "um arquivo do tauri" $'README.md\ntauri/core/src/lib.rs\n'
changed true "última linha sem fim de linha" 'tauri/package.json'
for file in .github/workflows/ci.yml scripts/smoke-tauri.sh scripts/smoke-tauri.ps1 scripts/read-image-text.swift \
  scripts/weigh-tauri.sh scripts/weigh-tauri.ps1 scripts/weigh-process.swift \
  scripts/check-forbidden.sh scripts/ci-tauri-changed.sh scripts/ci-ok.sh scripts/test-ci-rules.sh \
  scripts/ci-cargo-deny.sh scripts/fixtures/deny-forbidden-license/Cargo.toml Tests/shared/log-scrub.tsv; do
  changed true "$file" "$file"$'\n'
done

if [ "$failed" -gt 0 ]; then
  echo "test-ci-rules: $failed regra(s) do CI não se comportam como o AGENTS.md diz." >&2
  exit 1
fi
echo "test-ci-rules: o ci-ok e a escolha dos jobs do tauri seguem a regra."
