#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/.."
failed=0
needs() {
  jq -n --arg changes "$1" --arg decided "$2" --arg tauri "$3" --arg unit "${4:-success}" --arg prints "${5:-$3}" '{
    app: {result: "success", outputs: {}},
    changes: {result: $changes, outputs: (if $decided == "" then {} else {tauri: $decided} end)},
    prints: {result: $prints, outputs: {}},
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
ok falha "os pares do Mac e do Windows falharam" "$(needs success true success success failure)"
ok falha "o PR mexe no tauri e os pares foram pulados" "$(needs success true success success skipped)"
ok passa "PR sem tauri: os pares pulados junto" "$(needs success false skipped success skipped)"
ok falha "os pares falharam num PR sem tauri" "$(needs success false success success failure)"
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
for file in .github/workflows/ci.yml scripts/smoke-tauri.ps1 scripts/trace-tauri.ps1 scripts/weigh-tauri.ps1 scripts/test-weigh.ps1 \
  scripts/ruler.ps1 scripts/glass-line.ps1 scripts/test-glass-line.ps1 scripts/page-wait.ps1 scripts/test-page-wait.ps1 scripts/windows-clear.ps1 scripts/test-windows-clear.ps1 scripts/size-tauri.ps1 scripts/test-ruler.ps1 docs/regua-windows.json \
  scripts/check-forbidden.sh scripts/ci-tauri-changed.sh scripts/ci-ok.sh scripts/test-ci-rules.sh \
  scripts/ci-cargo-deny.sh scripts/pack-installer.sh scripts/side-by-side.swift scripts/prints-app.sh scripts/fixtures/deny-forbidden-license/Cargo.toml \
  Tests/shared/log-scrub.tsv Resources/demo-story.json Resources/themes.json Resources/text-sizes.json; do
  changed true "$file" "$file"$'\n'
done
changed false "outro recurso do app do Mac" $'Resources/menubar.png\n'

yml=.github/workflows/ci.yml
job() {
  awk -v head="  $1:" '$0 == head { on = 1; next } on && /^  [a-z]/ { exit } on { print }' "$yml"
}
broken() {
  echo "  - $1"
  failed=$((failed + 1))
}
tauri_job=$(job tauri)
ci_ok_needs=$(job ci-ok | grep -m1 'needs:')
[ "$(grep -c '          - name: ' <<<"$tauri_job")" = 1 ] || broken "a Bridge em Tauri é só do Windows (#6614): o tauri tem uma entrada só, a do Windows"
grep -q 'os: windows-latest' <<<"$tauri_job" || broken "o tauri / windows roda no windows-latest"
grep -qE 'xcode-27|macos-latest|bundle: app' <<<"$tauri_job" && broken "a Bridge em Tauri não é montada no macOS (#6614)"
grep -qE '^  tauri-macos' "$yml" && broken "não há job de Tauri no macOS (#6614)"
grep -q 'smoke-tauri.ps1' <<<"$tauri_job" || broken "o smoke do Windows continua no tauri / windows"
grep -q 'weigh-tauri.ps1' <<<"$tauri_job" || broken "a pesagem do Windows fica no tauri / windows"
grep -q 'trace-tauri.ps1' <<<"$tauri_job" || broken "o trace de fluidez do Windows fica no tauri / windows"
grep -q 'scripts/size-tauri.ps1' <<<"$tauri_job" || broken "o tamanho do instalador e da pasta instalada passa pela régua no tauri / windows"
grep -q 'scripts/test-ruler.ps1' <<<"$tauri_job" || broken "o teste da régua roda no tauri / windows"
[ "$ci_ok_needs" = "    needs: [changes, static, unit, app, tauri, prints]" ] || broken "o ci-ok espera só changes, static, unit, app, tauri e prints: $ci_ok_needs"
prints_job=$(job prints)
grep -q 'needs: \[app, tauri\]' <<<"$prints_job" || broken "o prints / pairs espera o app (os prints do Mac) e o tauri (os do Windows)"
grep -q 'side-by-side.swift' <<<"$prints_job" || broken "o prints / pairs monta os pares com o scripts/side-by-side.swift"
grep -q 'prints-app.sh' <<<"$(job app)" || broken "o build / app grava os prints do Mac (scripts/prints-app.sh)"

on_xcode=$(awk '/^  [a-z-]+:$/ { name = $1; sub(":", "", name) } /^    runs-on: xcode-27$/ { print name }' "$yml" | sort | tr '\n' ' ')
[ "$on_xcode" = "app unit " ] || broken "só o test / unit e o build / app usam o xcode-27, que quase não tem vaga (T12023): $on_xcode"
for name in static prints; do
  grep -q '^    runs-on: macos-26$' <<<"$(job "$name")" || broken "o job $name roda no macos-26 (T12023)"
done
for name in unit app; do
  grep -qE '^      DEVELOPER_DIR: /Applications/Xcode_[0-9.]+\.app/Contents/Developer$' <<<"$(job "$name")" || broken "o job $name fixa o Xcode no DEVELOPER_DIR"
done
xcodes=$(grep 'DEVELOPER_DIR:' "$yml" | sort -u | wc -l | tr -d ' ')
[ "$xcodes" = 1 ] && [ "$(grep -c 'DEVELOPER_DIR:' "$yml")" = 2 ] || broken "o DEVELOPER_DIR vale só no test / unit e no build / app, com o mesmo Xcode"
unit_job=$(job unit)
format=$(sed -n 's/^        run: \(swift format lint .*\)$/\1/p' <<<"$unit_job")
[ "$format" = "swift format lint --strict -r Sources Tests" ] || broken "o test / unit confere o formato com o swift format do Xcode fixo: '$format'"
[ "$(grep -E '^      - name: (format|build)$' <<<"$unit_job" | head -1)" = "      - name: format" ] || broken "o formato vem antes do build no test / unit"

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

waits() {
  local want=$1 what=$2 smoke=$3 wait=${4:-scripts/page-wait.ps1}
  local params=${5:-scripts/smoke-tauri.ps1} watch=${6:-tauri/core/src/window.rs}
  local got=passa
  scripts/check-page-waits.sh "$smoke" "$wait" "$params" "$watch" >/dev/null 2>&1 || got=falha
  if [ "$got" != "$want" ]; then
    echo "  - check-page-waits devia dar '$want' e deu '$got': $what"
    failed=$((failed + 1))
  fi
}
mkdir -p "$box/tidy/Sources" "$box/tidy/Tests" "$box/messy/Sources" "$box/messy/Tests"
cp .swift-format "$box/tidy/" && cp .swift-format "$box/messy/"
printf 'let one = 1\n' | tee "$box/tidy/Sources/One.swift" "$box/tidy/Tests/One.swift" "$box/messy/Sources/One.swift" >"$box/messy/Tests/One.swift"
printf 'let  two=2\n' >"$box/messy/Tests/Two.swift"
(cd "$box/tidy" && eval "$format") >/dev/null 2>&1 || broken "o passo format devia aceitar um arquivo bem formatado"
(cd "$box/messy" && eval "$format") >/dev/null 2>&1 && broken "o passo format devia recusar um arquivo mal formatado"
mkdir -p "$box/waits"
printf '%s\n' '$page = Wait-Page $app { param($seen) $seen -contains "Agentes" } "na abertura"' \
  'for ($i = 0; $i -lt 20 -and -not $back; $i++) {' '  Start-Sleep -Milliseconds 250' '  $back = $button.Current.IsEnabled' '}' >"$box/waits/good.ps1"
printf '%s\n' 'for ($i = 0; $i -lt 20 -and $said -notcontains $title; $i++) {' '  $app.Refresh()' '  $said = Read-Window $app.MainWindowHandle' '}' >"$box/waits/for.ps1"
printf '%s\n' 'for ($i = 0; $i -lt 30; $i++) { $texts = Read-Window $app.MainWindowHandle }' >"$box/waits/one-line.ps1"
printf '%s\n' 'do {' '  Start-Sleep -Milliseconds 500' '  $texts = @(Read-Window $app.MainWindowHandle)' '} while ($texts -notcontains $wanted)' >"$box/waits/do.ps1"
printf '%s\n' 'while ($null -eq $button) {' '  $button = $window.FindFirst($scope, $named)' '}' >"$box/waits/find.ps1"
printf '%s\n' 'foreach ($x in @(1)) {' '  for ($i = 0; $i -lt 10; $i++) {' '    if ($app.MainWindowHandle -ne [IntPtr]::Zero) { break }' '  }' '}' >"$box/waits/nested.ps1"
printf '%s\n' 'function Wait-Page($app) {' '  while ($true) {' '    if ($clock.Elapsed.TotalSeconds -ge 30) { break }' '  }' '}' >"$box/waits/bare-wait.ps1"
printf '%s\n' 'function Wait-Page($app) {' '  for ($i = 0; $i -lt 60; $i++) { }' '  if ($clock.Elapsed.TotalSeconds -ge $LoadSeconds) { }' '}' >"$box/waits/counted-wait.ps1"
printf '%s\n' 'function Open-Page($app) {' '}' >"$box/waits/no-wait.ps1"
printf '%s\n' 'param([int]$Seconds = 10, [int]$LoadSeconds = 30)' >"$box/waits/short-load.ps1"
printf '%s\n' 'param([int]$Seconds = 10, [int]$LoadSeconds = 50)' >"$box/waits/load-50.ps1"
printf '%s\n' 'param([int]$Seconds = 10)' >"$box/waits/no-load.ps1"
printf '%s\n' 'pub const PAGE_START_LIMIT: Duration = Duration::from_secs(10);' 'pub const PAGE_START_ASKS: u32 = 3;' >"$box/waits/watch.rs"
printf '%s\n' 'pub const PAGE_START_LIMIT: Duration = Duration::from_secs(10);' 'pub const PAGE_START_ASKS: u32 = 4;' >"$box/waits/watch-more.rs"
waits passa "o smoke de verdade" scripts/smoke-tauri.ps1
waits passa "a espera de 50 s cobre 3 pedidos de 10 s e a carga" "$box/waits/good.ps1" scripts/page-wait.ps1 "$box/waits/load-50.ps1" "$box/waits/watch.rs"
waits falha "a espera de 30 s desiste antes do vigia" "$box/waits/good.ps1" scripts/page-wait.ps1 "$box/waits/short-load.ps1" "$box/waits/watch.rs"
waits falha "o vigia ganhou um pedido e a espera não cresceu" "$box/waits/good.ps1" scripts/page-wait.ps1 "$box/waits/load-50.ps1" "$box/waits/watch-more.rs"
waits falha "o smoke sem o \$LoadSeconds" "$box/waits/good.ps1" scripts/page-wait.ps1 "$box/waits/no-load.ps1" "$box/waits/watch.rs"
waits passa "a espera pelo Wait-Page e um laço que espera o clique" "$box/waits/good.ps1"
waits falha "um laço que lê a janela com número solto" "$box/waits/for.ps1"
waits falha "um laço de uma linha que lê a janela" "$box/waits/one-line.ps1"
waits falha "um do/while que lê a janela" "$box/waits/do.ps1"
waits falha "um laço que procura um botão na janela" "$box/waits/find.ps1"
waits falha "um laço dentro de um foreach que olha a janela" "$box/waits/nested.ps1"
waits falha "o Wait-Page para em 30 s, e não no \$LoadSeconds" "$box/waits/good.ps1" "$box/waits/bare-wait.ps1"
waits falha "o Wait-Page conta voltas com número solto" "$box/waits/good.ps1" "$box/waits/counted-wait.ps1"
waits falha "não há Wait-Page" "$box/waits/good.ps1" "$box/waits/no-wait.ps1"

if [ "$failed" -gt 0 ]; then
  echo "test-ci-rules: $failed regra(s) do CI não se comportam como o AGENTS.md diz." >&2
  exit 1
fi
echo "test-ci-rules: o ci-ok, a escolha dos jobs do tauri, a Tauri só no Windows, o pacote do instalador e a espera da página do smoke seguem a regra."
