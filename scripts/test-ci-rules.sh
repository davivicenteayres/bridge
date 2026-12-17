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
  scripts/weigh-tauri.sh scripts/weigh-tauri.ps1 scripts/weigh-process.swift scripts/test-weigh.ps1 scripts/console-window-tauri.ps1 \
  scripts/check-forbidden.sh scripts/ci-tauri-changed.sh scripts/ci-ok.sh scripts/test-ci-rules.sh \
  scripts/ci-cargo-deny.sh scripts/pack-installer.sh scripts/fixtures/deny-forbidden-license/Cargo.toml \
  Tests/shared/log-scrub.tsv; do
  changed true "$file" "$file"$'\n'
done

yml=.github/workflows/ci.yml
job() {
  awk -v head="  $1:" '$0 == head { on = 1; next } on && /^  [a-z]/ { exit } on { print }' "$yml"
}
broken() {
  echo "  - $1"
  failed=$((failed + 1))
}
tauri_job=$(job tauri)
smoke_job=$(job tauri-macos-smoke)
ci_ok_needs=$(job ci-ok | grep -m1 'needs:')
grep -q 'os: xcode-27' <<<"$tauri_job" || broken "o tauri / macos devia rodar no xcode-27"
grep -q 'smoke-tauri.sh' <<<"$tauri_job" && broken "o tauri / macos não abre a janela: o smoke do Mac é o tauri / macos-smoke"
grep -q 'smoke-tauri.ps1' <<<"$tauri_job" || broken "o smoke do Windows continua no tauri / windows"
grep -q 'console-window-tauri.ps1' <<<"$tauri_job" || broken "o ajudante do console é provado no tauri / windows, com o bridge.exe montado"
grep -q 'runs-on: macos-latest' <<<"$smoke_job" || broken "o tauri / macos-smoke devia rodar no macos-latest"
grep -q 'timeout-minutes:' <<<"$smoke_job" || broken "o tauri / macos-smoke precisa de timeout-minutes"
grep -q 'scripts/smoke-tauri.sh' <<<"$smoke_job" || broken "o tauri / macos-smoke devia abrir a janela"
grep -q 'tauri-macos-window-' <<<"$smoke_job" || broken "o tauri / macos-smoke devia subir o print com o sha no nome"
grep -q 'weigh-tauri.ps1' <<<"$tauri_job" || broken "a pesagem do Windows fica no tauri / windows"
grep -q 'weigh-tauri.sh' <<<"$tauri_job" && broken "o tauri / macos não pesa o app: no xcode-27 a janela abre em branco"
grep -q 'scripts/weigh-tauri.sh' <<<"$smoke_job" || broken "a pesagem do Mac fica no tauri / macos-smoke"
[ "$ci_ok_needs" = "    needs: [changes, static, unit, app, tauri]" ] || broken "o ci-ok espera só changes, static, unit, app e tauri (o smoke do Mac fica de fora): $ci_ok_needs"

pack() {
  local want=$1 what=$2
  shift 2
  local got=0
  scripts/pack-installer.sh "$@" >/dev/null 2>&1 || got=$?
  if [ "$got" != "$want" ]; then
    echo "  - pack-installer devia sair com $want e saiu com $got: $what"
    failed=$((failed + 1))
  fi
}
box=$(mktemp -d)
trap 'rm -rf "$box"' EXIT
mkdir -p "$box/none" "$box/one" "$box/two"
printf 'instalador de mentira\n' >"$box/one/Bridge_0.1.0_x64-setup.exe"
printf 'outro arquivo\n' >"$box/one/Bridge_0.1.0_x64-setup.nsis.zip"
printf 'a\n' >"$box/two/Bridge_0.1.0_x64-setup.exe"
printf 'b\n' >"$box/two/Bridge_0.2.0_x64-setup.exe"
pack 2 "sem argumento"
pack 2 "um argumento só" "$box/one"
pack 1 "nenhum instalador" "$box/none" "$box/out-none"
pack 1 "dois instaladores" "$box/two" "$box/out-two"
pack 0 "um instalador" "$box/one" "$box/out"
if [ -d "$box/out-none" ] || [ -d "$box/out-two" ]; then
  echo "  - pack-installer criou a pasta de saída sem instalador"
  failed=$((failed + 1))
fi
if [ "$(ls "$box/out" 2>/dev/null | tr '\n' ' ')" != "Bridge_0.1.0_x64-setup.exe Bridge_0.1.0_x64-setup.exe.sha256 " ]; then
  echo "  - pack-installer devia deixar só o instalador e o .sha256: $(ls "$box/out" 2>/dev/null | tr '\n' ' ')"
  failed=$((failed + 1))
fi
if ! (cd "$box/out" && { sha256sum -c Bridge_0.1.0_x64-setup.exe.sha256 2>/dev/null || shasum -a 256 -c Bridge_0.1.0_x64-setup.exe.sha256; } >/dev/null 2>&1); then
  echo "  - o .sha256 do pack-installer não confere com o instalador"
  failed=$((failed + 1))
fi
want="$(printf 'instalador de mentira\n' | { sha256sum 2>/dev/null || shasum -a 256; } | cut -d' ' -f1)  Bridge_0.1.0_x64-setup.exe"
if [ "$(cat "$box/out/Bridge_0.1.0_x64-setup.exe.sha256" 2>/dev/null)" != "$want" ]; then
  echo "  - o .sha256 do pack-installer devia ser a linha do sha256sum: $want"
  failed=$((failed + 1))
fi

if [ "$failed" -gt 0 ]; then
  echo "test-ci-rules: $failed regra(s) do CI não se comportam como o AGENTS.md diz." >&2
  exit 1
fi
echo "test-ci-rules: o ci-ok, a escolha dos jobs do tauri, o smoke do Mac à parte e o pacote do instalador seguem a regra."
