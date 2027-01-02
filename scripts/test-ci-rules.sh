#!/usr/bin/env bash
set -uo pipefail
whole=
cd "$(dirname "$0")/.."
failed=0
parts="tauri-build tauri-buttons tauri-checks tauri-english tauri-login tauri-smoke tauri-update tauri-weigh"
needs() {
  jq -n --arg changes "$1" --arg decided "$2" --arg tauri "$3" --arg mac "${4:-success}" --arg prints "${5:-$3}" --arg wants "${6-true}" --arg parts "$parts" '{
    changes: {result: $changes, outputs: ((if $decided == "" then {} else {tauri: $decided, "host-mac": $decided} end) + (if $wants == "" then {} else {mac: $wants} end) + {english: "false"})},
    mac: {result: $mac, outputs: {prints: "success"}},
    "mac-prints": {result: $mac, outputs: {}},
    "mac-english": {result: "skipped", outputs: {}},
    prints: {result: $prints, outputs: {}},
    host: {result: $tauri, outputs: {}},
    "host-mac": {result: $tauri, outputs: {}},
    static: {result: "success", outputs: {}}
  } + ([$parts | split(" ")[] | {(.): {result: $tauri, outputs: {}}}] | add)'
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
for result in failure skipped cancelled; do
  ok falha "o mac / tests and app deu $result num PR sem tauri" "$(needs success false skipped "$result")"
  ok falha "o mac / tests and app deu $result e o resto passou, com os pares" "$(needs success true success "$result" success)"
done
ok passa "PR só do Windows: o Mac pulado porque o changes disse, com os pares" "$(needs success true success skipped success false)"
ok passa "PR só de documentação: nem Mac nem tauri" "$(needs success false skipped skipped skipped false)"
ok passa "o changes disse que não precisava, e o Mac rodou e passou" "$(needs success true success success success false)"
ok falha "o Mac pulado sem o changes dizer nada" "$(needs success true success skipped success "")"
ok falha "o Mac pulado e o changes falhou" "$(needs failure true success skipped success false)"
ok falha "PR só do Windows com os pares pulados" "$(needs success true success skipped skipped false)"
for result in failure cancelled; do
  ok falha "o Mac deu $result num PR que não precisava dele" "$(needs success true success "$result" success false)"
done
ok falha "o changes foi pulado" "$(needs skipped false skipped)"
ok falha "os pares do Mac e do Windows falharam" "$(needs success true success success failure)"
ok falha "o PR mexe no tauri e os pares foram pulados" "$(needs success true success success skipped)"
ok passa "PR sem tauri: os pares pulados junto" "$(needs success false skipped success skipped)"
ok falha "os pares falharam num PR sem tauri" "$(needs success false success success failure)"
for part in $parts host host-mac; do
  for result in failure cancelled skipped; do
    ok falha "só o $part deu $result" "$(needs success true success | jq --arg part "$part" --arg result "$result" '.[$part].result = $result')"
  done
  ok falha "falta o $part" "$(needs success true success | jq --arg part "$part" 'del(.[$part])')"
done
for result in failure cancelled skipped; do
  ok falha "só as outras imagens do Mac deram $result" "$(needs success true success | jq --arg result "$result" '."mac-prints".result = $result')"
done
english() {
  needs success true success | jq --arg asked "$1" --arg result "$2" '.changes.outputs.english = $asked | ."mac-english".result = $result'
}
ok passa "as telas do Mac em inglês, pedidas e verdes" "$(english true success)"
ok falha "as telas do Mac em inglês, pedidas e puladas" "$(english true skipped)"
ok falha "as telas do Mac em inglês puladas sem o changes dizer nada" "$(english "" skipped)"
for result in failure cancelled; do
  ok falha "as telas do Mac em inglês deram $result" "$(english true "$result")"
done
rehearsed() {
  local mac=success
  [ "$1" = true ] || mac=skipped
  needs success true success "$mac" success "$1" | jq --arg asked "$2" --arg result "$3" '(if $asked == "" then del(.changes.outputs["host-mac"]) else .changes.outputs["host-mac"] = $asked end) | ."host-mac".result = $result'
}
ok passa "ensaio sem Mac: o host / mac pulado porque o changes disse" "$(rehearsed false false skipped)"
ok falha "o host / mac pulado, e o changes disse que rodava" "$(rehearsed false true skipped)"
ok falha "o host / mac pulado sem o changes dizer nada" "$(rehearsed false "" skipped)"
ok falha "o host / mac dispensado num run que pede o Mac" "$(rehearsed true false skipped)"
for result in failure cancelled; do
  ok falha "o host / mac deu $result num ensaio sem Mac" "$(rehearsed false false "$result")"
done
ok falha "falta um job" "$(needs success true success | jq 'del(.mac)')"
ok falha "os dois jobs antigos no lugar do mac" "$(needs success true success | jq '.unit = .mac | .app = .mac | del(.mac)')"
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
changed false "só Swift" $'Sources/BridgeCore/Presets.swift\nTests/BridgeCoreTests/PresetsTests.swift\nREADME.md\n'
changed false "nenhum arquivo" ""
changed false "pasta com nome parecido" $'docs/tauri/notas.md\nSources/tauri.swift\nscripts/smoke-app.sh\n'
changed true "um arquivo do tauri" $'README.md\ntauri/core/src/lib.rs\n'
changed true "última linha sem fim de linha" 'tauri/package.json'
for file in .github/workflows/ci.yml scripts/login-windows.ps1 scripts/window-hands.ps1 scripts/first-agent-windows.ps1 scripts/get-caddy.sh scripts/ci-accounts.sh scripts/smoke-tauri.ps1 scripts/test-console-of.ps1 scripts/trace-tauri.ps1 scripts/weigh-tauri.ps1 scripts/warm-tauri.ps1 scripts/test-weigh.ps1 \
  scripts/ruler.ps1 scripts/glass-line.ps1 scripts/test-glass-line.ps1 scripts/page-wait.ps1 scripts/test-page-wait.ps1 scripts/windows-clear.ps1 scripts/test-windows-clear.ps1 scripts/size-tauri.ps1 scripts/erase-windows.ps1 scripts/english-windows.ps1 scripts/find-portuguese.py scripts/demo-in-portuguese.json scripts/update-windows.ps1 scripts/update-alive-windows.ps1 scripts/real-list-windows.ps1 Sources/BridgeCore/BackgroundSessions.swift Sources/BridgeCore/FreshSessions.swift scripts/get-claude.sh scripts/test-ruler.ps1 scripts/regua-windows.json \
  scripts/check-forbidden.sh scripts/ci-tauri-changed.sh scripts/ci-ok.sh scripts/test-ci-rules.sh \
  scripts/check-test-login.sh scripts/ci-cargo-deny.sh scripts/pack-installer.sh scripts/check-app-commands.sh scripts/side-by-side.py scripts/prints-app.sh scripts/ci-mac-prints.sh scripts/ci-mac-proof.sh scripts/fixtures/deny-forbidden-license/Cargo.toml \
  Tests/shared/log-scrub.tsv Resources/demo-story.json Resources/themes.json Resources/text-sizes.json Resources/first-open.json Resources/open-on-windows.md Resources/words/host.json Tests/shared/first-open.tsv; do
  changed true "$file" "$file"$'\n'
done
changed false "outro recurso do app do Mac" $'Resources/menubar.png\n'

mac_reads() {
  local want=$1 what=$2 files=$3
  local got
  got=$(printf '%s' "$files" | scripts/ci-mac-changed.sh)
  if [ "$got" != "$want" ]; then
    echo "  - ci-mac-changed devia dizer '$want' e disse '$got': $what"
    failed=$((failed + 1))
  fi
}
mac_reads false "só a tela e a janela do Windows" $'tauri/src/App.tsx\ntauri/src/style.css\ntauri/src-tauri/src/main.rs\ntauri/win-sys/src/lib.rs\n'
mac_reads false "o smoke do Windows e a documentação" $'scripts/smoke-tauri.ps1\ndocs/notas.md\nSECURITY.md\n'
mac_reads true "a prova final corre no Mac com o código do Windows" $'tauri/prova/src/link.rs\n'
mac_reads true "o elo do Windows, que a prova final liga ao Mac" $'tauri/core/src/elo/client.rs\n'
mac_reads true "um PR misto" $'tauri/src/App.tsx\nSources/BridgeCore/Presets.swift\n'
mac_reads true "só o Tests/shared" $'Tests/shared/log-scrub.tsv\n'
mac_reads true "nenhum arquivo: na dúvida, roda" ""
mac_reads true "última linha sem fim de linha" $'tauri/src/App.tsx\nPackage.swift'
for file in Package.swift Package.resolved Resources/menubar.png Sources/KiwiBridge/a.rs Tests/BridgeCoreTests/notas.md .github/workflows/ci.yml .github/workflows/outro.md \
  scripts/smoke-app.sh scripts/ci-ok.sh scripts/side-by-side.py scripts/window-fits.swift \
  tauri/host/src/main.rs tauri/host/Cargo.toml tauri/core/src/lib.rs tauri/Cargo.toml tauri/Cargo.lock tauri/rust-toolchain.toml \
  tauri/package.json tauri/src-tauri/tauri.conf.json tauri/core/src/novo.tsv tauri/core/src/elo/novo.txt docs/prova.json LICENSE outra/pasta.rs; do
  mac_reads true "$file" "$file"$'\n'
done
while IFS= read -r file; do
  mac_reads true "amostra do tauri, que um teste do Mac pode ler: $file" "$file"$'\n'
done < <(git ls-files 'tauri/*.txt' 'tauri/*.json' 'tauri/*.jsonl' 'tauri/*.zsh')
named=0
while IFS= read -r file; do
  git ls-files --error-unmatch -- "$file" >/dev/null 2>&1 || continue
  named=$((named + 1))
  mac_reads true "um teste em Swift lê: $file" "$file"$'\n'
done < <(grep -rhoE '(appending|appendingPathComponent)\((path: )?"[^"\\]+"' Tests | sed -E 's/^[^"]*"//; s/"$//' | sort -u)
if [ "$named" -lt 5 ]; then
  echo "  - só achei $named arquivos do repo lidos pelos testes em Swift: a busca deixou de funcionar?"
  failed=$((failed + 1))
fi

yml=.github/workflows/ci.yml
job() {
  awk -v head="  $1:" '$0 == head { on = 1; next } on && /^  [a-z]/ { exit } on { print }' "$yml"
}
broken() {
  echo "  - $1"
  failed=$((failed + 1))
}
ci_ok_needs=$(job ci-ok | grep -m1 'needs:')
for part in $parts; do
  body=$(job "$part")
  grep -q '^    runs-on: windows-latest$' <<<"$body" || broken "o $part roda no windows-latest: a Bridge em Tauri é só do Windows (#6614)"
  grep -q "^    if: needs.changes.outputs.tauri == 'true'$" <<<"$body" || broken "o $part só é pulado quando o PR não mexe no tauri"
  grep -q 'continue-on-error' <<<"$body" && broken "nenhum passo do $part esconde a falha com continue-on-error"
done
for part in tauri-smoke tauri-weigh; do
  grep -q '^    needs: \[changes, tauri-build\]$' <<<"$(job "$part")" || broken "o $part usa o app que o tauri-build montou"
  grep -q 'tauri build' <<<"$(job "$part")" && broken "o $part não monta o app de novo: mede o mesmo que os outros"
done
grep -qE '^  tauri-macos|bundle: app' "$yml" && broken "não há job de Tauri no macOS (#6614)"
in_job() {
  grep -qF -- "$2" <<<"$(job "$1")" || broken "falta no $1: $2"
}
in_job tauri-build 'run: bun run tauri build --bundles nsis --config src-tauri/installer.conf.json --config "{\"version\":\"$KB_VERSION\"}"'
in_job tauri-build 'run: echo "KB_VERSION=$(../scripts/version.sh)" >>"$GITHUB_ENV"'
in_job tauri-build "run: rm -rf target/release/bundle/nsis"
in_job tauri-build "run: ../scripts/stage-host.sh"
in_job tauri-build "run: ../scripts/check-app-commands.sh target/release/build"
rehearsal="github.event_name == 'workflow_dispatch' && !inputs.mac"
[ "$(job changes | grep -cF "REHEARSAL: \${{ $rehearsal }}")" = 2 ] || broken "as duas decisões do changes sobre o Mac sabem que é um ensaio, e só o pedido à mão o pode ser (T21355)"
[ "$(job changes | grep -c 'REHEARSAL: ')" = 2 ] || broken "o changes só tem uma maneira de dizer que é um ensaio (T21355)"
in_job ci-ok "name: \${{ $rehearsal && 'ensaio sem Mac, não vale pra merge' || 'ci-ok' }}"
[ "$(grep -A7 '^  workflow_dispatch:$' "$yml" | grep -c '^        default: true$')" = 1 ] || broken "sem dizer nada, o pedido à mão roda o Mac"
mac_body=$(job mac)
in_job mac "run: KB_VERSION=\$(../scripts/version.sh) cargo build --release --locked -p bridge-host --bin bridge-host"
grep -q '/bridge-host" "$APP/Contents/MacOS/bridge-host"$' scripts/build-app.sh || broken "o app do Mac leva o bridge-host (T13438)"
grep -q '^    needs: changes$' <<<"$mac_body" && grep -q "^    if: needs.changes.outputs.mac == 'true'$" <<<"$mac_body" || broken "o mac / tests and app só é pulado quando o changes diz que não precisa (T13062)"
tree_body=$(job mac-prints)
grep -q 'mac-tree' <<<"$mac_body" && broken "a prova mac-tree só sai depois dos dois trabalhos do Mac, e não do primeiro"
grep -B3 'the tree that passed' <<<"$tree_body" | grep -qx '        run: test "$MAC" = success' || broken "logo antes da prova, o mac / prints confere que o mac / tests and app passou"
grep -qx '          MAC: ${{ needs.mac.result }}' <<<"$tree_body" || broken "o mac / prints lê o resultado do mac / tests and app"
grep -qx "    if: \${{ !cancelled() \&\& needs.changes.outputs.mac == 'true' \&\& needs.mac.outputs.app == 'success' }}" <<<"$tree_body" || broken "o mac / prints corre quando o app ficou montado, mesmo com um teste vermelho"
grep -q '^    runs-on: macos-26$' <<<"$tree_body" && grep -q '^    timeout-minutes: 30$' <<<"$tree_body" || broken "as outras imagens do Mac são tiradas numa macos-26 comum, e em 30 min no máximo (T12911)"
grep -q 'continue-on-error' <<<"$tree_body" && broken "nenhum passo do mac / prints esconde a falha"
grep -qx '        run: scripts/prints-app.sh rest' <<<"$tree_body" || broken "o mac / prints tira as imagens que o mac / tests and app não tira"
names=$(for part in pairs rest; do SMOKE_SHA=abcdef1 scripts/prints-app.sh "$part" names; done | sort)
[ -n "$names" ] && [ "$names" = "$(SMOKE_SHA=abcdef1 scripts/prints-app.sh all names | sort)" ] && [ -z "$(uniq -d <<<"$names")" ] || broken "cada imagem do Mac é tirada uma vez só, num dos dois trabalhos"
paired=$(python3 -I - <<'PY'
import importlib.util, sys, types
pil = types.ModuleType("PIL")
for name in ("Image", "ImageCms", "ImageDraw", "ImageFont", "ImageStat"):
    setattr(pil, name, types.ModuleType(name))
sys.modules["PIL"] = pil
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("pairs", "scripts/side-by-side.py")
pairs = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pairs)
print("\n".join(sorted({f"bridge-mac-{section}-{theme}{colors}-abcdef1.png" for section, theme, colors, _, _ in pairs.wanted()})))
PY
)
[ -n "$paired" ] && [ "$(SMOKE_SHA=abcdef1 scripts/prints-app.sh pairs names | LC_ALL=C sort)" = "$paired" ] || broken "o mac / tests and app tira as imagens que o side-by-side.py pede, e só essas: $(diff <(echo "$paired") <(SMOKE_SHA=abcdef1 scripts/prints-app.sh pairs names | LC_ALL=C sort) | grep '^[<>]' | tr '\n' ' ')"
grep -A1 'steps.tree.outputs.tree' <<<"$tree_body" | grep -q 'mac-tree.txt' || broken "o mac / tests and app deixa a prova mac-tree-<árvore> do que passou (T13062)"
[ "$(grep -c '^      - ' <<<"${tree_body#*the tree that passed}")" = 1 ] || broken "a prova do mac / tests and app é o último passo: nada pode falhar depois dela (T13062)"
awk '/the tree that passed/ { on = 1 } on && /^        if:/ { found = 1 } END { exit !found }' <<<"$tree_body" && broken "a prova só sai com todos os passos verdes: sem if próprio (T13062)"
in_job changes 'scripts/ci-mac-decide.sh "$EVENT" "$FROM" "$HEAD_SHA"'
kept="\${{ hashFiles('tauri/rust-toolchain.toml', 'tauri/Cargo.lock') }}"
in_job changes "MAC_KEEPS: mac-host-macOS-ARM64-$kept"
in_job mac "key: mac-host-\${{ runner.os }}-\${{ runner.arch }}-$kept"
for run in scripts/ci-cargo-deny.sh ./scripts/test-weigh.ps1 ./scripts/test-ruler.ps1 ./scripts/test-glass-line.ps1 ./scripts/test-page-wait.ps1 ./scripts/test-windows-clear.ps1 ./scripts/test-windows-fetch.ps1 ./scripts/test-windows-kept.ps1 \
  "bun run check" "cargo fmt --all --check" "cargo clippy --workspace --all-targets --locked -- -D warnings" "cargo test --workspace --locked"; do
  in_job tauri-checks "run: $run"
done
for run in ./scripts/test-console-of.ps1 "./scripts/smoke-tauri.ps1 10 -Demo -Tray" "scripts/pack-installer.sh tauri/target/release/bundle/nsis tauri/target/installer" ./scripts/size-tauri.ps1; do
  in_job tauri-smoke "run: $run"
done
in_job tauri-buttons 'run: ./scripts/buttons-windows.ps1 -App tauri/target/release/bridge.exe -Fake tauri/target/fake/fake-claude.exe -Shots tauri/target/buttons'
in_job tauri-buttons 'run: ./scripts/awake-windows.ps1 -App tauri/target/release/bridge.exe -FakeHost tauri/target/fake/fake-host.exe -Shots tauri/target/buttons'
in_job mac 'run: scripts/check-owner-answer.sh'
in_job mac-prints 'run: scripts/quiet-mac.sh build/to-print/fake-claude'
in_job mac-prints 'run: scripts/downloaded-mac.sh build/to-print/Bridge_*.dmg'
[[ "$(job mac-prints | grep -oE 'scripts/[a-z-]+-mac\.sh' | tail -1)" = scripts/downloaded-mac.sh ]] || broken "a downloaded-mac deixa o pedido de senha do macOS na tela: é a última prova do mac / prints (T20555)"
in_job mac-prints 'run: scripts/presets-mac.sh build/to-print/fake-claude'
in_job mac-prints 'run: scripts/home-buttons-mac.sh build/to-print/kb-prova build/to-print/fake-claude clicks'
in_job mac-english 'run: scripts/home-buttons-mac.sh build/to-print/kb-prova build/to-print/fake-claude waits'
in_job mac-english 'run: scripts/join-mac.sh'
in_job mac-english 'run: scripts/delete-asks-mac.sh'
in_job mac-prints 'scripts/terminals-mac.sh "$terminal" build/to-print/fake-claude || failed=1'
in_job mac-english 'PRINTS_LANGUAGE: en'
in_job mac-english 'PRINTS_TEXT_SIZE: maximo'
english_on_mac=$(job mac-english)
grep -q '^    runs-on: macos-26$' <<<"$english_on_mac" && grep -qF "    if: \${{ !cancelled() && needs.changes.outputs.english == 'true' && needs.mac.outputs.app == 'success' }}" <<<"$english_on_mac" || broken "o mac / english só corre a pedido, numa macos-26 comum, com o app já montado (T20106)"
grep -q 'PRINTS_LANGUAGE' <<<"$(job mac-prints)" && broken "o mac / prints não espera pelas telas em inglês (T20106)"
grep -qF "      english: \${{ github.event_name == 'workflow_dispatch' && inputs.english }}" <<<"$(job changes)" || broken "só um pedido à mão liga o mac / english (T20106)"
in_job tauri-english 'run: ./scripts/english-windows.ps1 -App tauri/target/release/bridge.exe -Shots tauri/target/english -Size ${{ matrix.size }}'
in_job static 'run: scripts/test-find-portuguese.sh'
in_job static 'run: scripts/test-check-private-paths.sh && scripts/check-private-paths.sh'
in_job tauri-english 'size: [padrao, maximo]'
in_job mac-prints 'run: scripts/update-alive-mac.sh "$BEFORE" build/app.noindex/Bridge.app build/to-print/fake-claude'
in_job mac-prints 'build/to-print/kb-asks --claude "$(scripts/get-claude.sh "$RUNNER_TEMP/claude")"'
in_job tauri-update 'run: ./scripts/update-alive-windows.ps1 -Claude tauri/target/fake/fake-claude.exe -Shots tauri/target/alive -Before $env:BEFORE'
in_job tauri-update 'run: tauri/target/fake/kb-asks.exe --claude "$(scripts/get-claude.sh "$RUNNER_TEMP/claude")"'
in_job tauri-update 'run: ./scripts/update-windows.ps1 -Before $env:BEFORE'
in_job tauri-update "run: ./scripts/first-agent-windows.ps1 -Claude tauri/target/fake/fake-claude.exe -Shots tauri/target/first-agent"
in_job tauri-update 'run: ./scripts/erase-windows.ps1'
in_job tauri-weigh 'run: ./scripts/weigh-tauri.ps1 ${{ matrix.args }}'
weighed=$(job tauri-weigh | sed -n 's/^            args: //p' | tr '\n' '|')
[ "$weighed" = "-Only 0|-Only 5|-Only bandeja|-Only tunel|-Glass mica,acrylic|-FirstOpen 30,60 -Seconds 30|" ] || broken "o tauri-weigh pesa com 0 sessões, com 5, com 5 na bandeja, com o túnel, com cada vidro e com a primeira abertura, cada um na sua máquina: $weighed"
in_job tauri-smoke "uses: oven-sh/setup-bun@"
for run in "-TurnOnMotion" "-Glass mica -TurnOnMotion" "-Glass acrylic -TurnOnMotion" "-Spring -TurnOnMotion"; do
  in_job tauri-smoke "run: ./scripts/trace-tauri.ps1 $run"
done
[ "$(job tauri-weigh | grep '^        run: ' | head -1)" = "        run: ./scripts/warm-tauri.ps1" ] || broken "o tauri-weigh abre o app uma vez antes de medir: a primeira abertura da máquina não conta (T12911)"
traced=$(job tauri-smoke | grep -oE '^        run: ./scripts/(smoke|trace)-tauri.ps1.*' | sed 's#^        run: ./scripts/##' | tr '\n' '|')
[ "$traced" = "smoke-tauri.ps1 10 -Demo -Tray|trace-tauri.ps1 -WarmUp -TurnOnMotion|trace-tauri.ps1 -TurnOnMotion|trace-tauri.ps1 -Glass mica -TurnOnMotion|trace-tauri.ps1 -Glass acrylic -TurnOnMotion|trace-tauri.ps1 -Spring -TurnOnMotion|" ] || broken "depois do smoke vem um trace de aquecimento, um só, os três que contam e o da mola à força (T21328): a primeira passagem de uma máquina é lenta (T12911): $traced"
grep -q 'trace-tauri' <<<"$(job tauri-weigh)" && broken "o peso e o trace nunca dividem a mesma máquina (T12911)"
grep -q 'weigh-tauri' <<<"$(job tauri-smoke)" && broken "o peso e o trace nunca dividem a mesma máquina (T12911)"
[ "$ci_ok_needs" = "    needs: [changes, static, mac, mac-prints, mac-english, ${parts// /, }, prints, host, host-mac]" ] || broken "o ci-ok espera changes, static, mac, mac-prints, mac-english, cada parte do tauri, prints, host e host-mac: $ci_ok_needs"
[ "$(job ci-ok | grep '^    if:')" = "    if: always()" ] || broken "o ci-ok roda sempre (if: always()): pulado, o GitHub conta como aprovado (T12215)"
host_job=$(job host)
grep -q '^    runs-on: ubuntu-latest$' <<<"$host_job" || broken "o anfitrião também roda no Linux, que é onde vai viver (T13437)"
grep -q "^    if: needs.changes.outputs.tauri == 'true'$" <<<"$host_job" || broken "o host / linux só é pulado quando o PR não mexe no tauri"
grep -q 'continue-on-error' <<<"$host_job" && broken "nenhum passo do host / linux esconde a falha com continue-on-error"
for run in "cargo clippy -p bridge-host -p fake-accounts --all-targets --locked -- -D warnings" "cargo test -p bridge-host -p fake-accounts --locked" ../scripts/check-test-key.sh ../scripts/test-host-terminal.sh; do
  in_job host "run: $run"
done
for name in host tauri-checks; do
  in_job "$name" "run: ../scripts/real-host.sh"
done
in_job mac "run: scripts/real-host.sh"
in_job mac "run: scripts/pack-mac-app.sh build/handed"
in_job mac-prints "run: scripts/disk-mac.sh build/to-print"
engine_on_mac=$(job host-mac)
grep -qx '        run: cargo test -p bridge-host -p bridge-core --locked' <<<"$engine_on_mac" || broken "o host / mac corre os testes do motor, e nada depois deles esconde a falha (T17159)"
grep -qE '^      (- |  )if:' <<<"$engine_on_mac" && broken "nenhum passo do host / mac se pode pular (T17159)"
grep -q '^    runs-on: macos-26$' <<<"$engine_on_mac" && grep -q '^    timeout-minutes: 20$' <<<"$engine_on_mac" || broken "o motor que fala com os outros computadores também é testado num Mac, na macos-26 comum, que é grátis, e em 20 min no máximo (T17159)"
grep -q "^    if: needs.changes.outputs.host-mac == 'true'$" <<<"$engine_on_mac" || broken "o host / mac só é pulado quando o changes diz que não precisa (T17159, T21355)"
decides() {
  awk '/^        id: decide$/ { on = 1 } on && /^      - name:/ { exit } on && text { sub(/^          /, ""); print } on && /^        run: \|$/ { text = 1 }' <<<"$(job changes)"
}
says() {
  local want=$1 what=$2 event=$3 rehearsal=$4
  local out summary got
  out=$(mktemp)
  summary=$(mktemp)
  EVENT=$event REHEARSAL=$rehearsal BASE=HEAD HEAD_SHA=HEAD GITHUB_OUTPUT=$out GITHUB_STEP_SUMMARY=$summary bash -euo pipefail -c "$(decides)" >/dev/null 2>&1
  got="$(sort "$out" | tr '\n' ' ')$(grep -c 'o host / mac ficou por provar' "$summary")"
  rm -f "$out" "$summary"
  [ "$got" = "$want" ] || broken "$what: devia dizer '$want' e disse '$got'"
}
says "host-mac=false tauri=true 1" "um ensaio sem Mac não roda o host / mac, e o resumo da corrida diz que ficou por provar (T21355)" workflow_dispatch true
says "host-mac=true tauri=true 0" "pedido à mão com o Mac, o host / mac roda (T21355)" workflow_dispatch false
says "host-mac=true tauri=true 0" "no main, o host / mac roda (T21355)" push false
grep -q 'continue-on-error' <<<"$engine_on_mac" && broken "nenhum passo do host / mac esconde a falha com continue-on-error"
in_job host "run: ../scripts/two-computers.sh"
fake_with_the_app() {
  awk '
    function over() { if (step ~ /fake-accounts/ && step ~ /tauri build|stage-host|build-app|pack-installer|--release/) print name; step = "" }
    /^      - / { over(); name = $0 }
    /^  [a-z-]+:$/ { over() }
    { step = step $0 "\n" }
    END { over() }' "$1"
}
bad=$(mktemp)
printf '%s\n' '      - name: junto' '        run: |' '          cargo build -p fake-accounts' '          bun run tauri build --bundles nsis' '      - name: outro' '        run: true' >"$bad"
[ "$(fake_with_the_app "$bad")" = "      - name: junto" ] || broken "a trava do servidor imitado não vê o passo que o mistura com o app (T16592)"
rm -f "${bad:?}"
[ -z "$(fake_with_the_app "$yml")" ] || broken "o servidor imitado nunca se monta no passo que monta o app: $(fake_with_the_app "$yml") (T16592)"
for part in tauri-build mac; do
  grep -q 'fake-accounts' <<<"$(job "$part")" && broken "o servidor imitado não entra no $part, que monta o app (T16592)"
done
grep -l 'fake-accounts' scripts/stage-host.sh scripts/build-app.sh scripts/pack-installer.sh tauri/src-tauri/*.json && broken "o servidor imitado não vai com o app (T16592)"
for crate in tauri/*/Cargo.toml; do
  [ "$crate" = tauri/fake-accounts/Cargo.toml ] && continue
  awk '/^\[/ { on = ($0 !~ /dev-dependencies/) } on && /fake-accounts/ { found = 1 } END { exit !found }' "$crate" && broken "só os testes usam o servidor imitado: $crate (T16592)"
done
grep -lE 'keys-from-the-bridge|all-features' "$yml" scripts/stage-host.sh scripts/build-app.sh scripts/pack-installer.sh tauri/src-tauri/Cargo.toml tauri/prova/Cargo.toml && broken "só a prova das duas casas monta o programa com chaves de fora do chip (T17135)"
for it in core fake-accounts host prova win-sys; do
  grep -qxF "      - tauri/$it/**" .github/workflows/two-houses.yml || broken "a prova das duas casas corre quando muda o tauri/$it (T17135)"
done
for it in Cargo.lock Cargo.toml rust-toolchain.toml; do
  grep -qxF "      - tauri/$it" .github/workflows/two-houses.yml || broken "a prova das duas casas corre quando muda o tauri/$it (T17135)"
done
grep -lE 'keys-from-afar|keys_from_afar' "$yml" scripts/stage-host.sh scripts/build-app.sh scripts/pack-installer.sh scripts/pack-mac-app.sh scripts/pack-host.sh tauri/src-tauri/*.json tauri/src-tauri/*.nsh tauri/src-tauri/Cargo.toml && broken "o programa que responde a pedidos de chave só existe na prova das duas casas (T19214)"
grep -lE 'open_relay|two-houses' "$yml" scripts/stage-host.sh scripts/build-app.sh scripts/pack-installer.sh tauri/src-tauri/*.json && broken "o relé aberto só existe na prova das duas casas (T17135)"
grep -q '^compile_error!' tauri/host/examples/open_relay.rs && grep -B1 '^compile_error!' tauri/host/examples/open_relay.rs | grep -qxF '#[cfg(not(debug_assertions))]' || broken "o relé aberto não compila numa versão que se entrega (T17135)"
awk '/^\[/ { on = ($0 !~ /dev-dependencies/) } on && /^iroh-relay/ { found = 1 } END { exit !found }' tauri/host/Cargo.toml && broken "o servidor do relé só entra nos testes do bridge-host (T17135)"
for it in core fake-accounts host prova; do
  grep -qxF "      - tauri/$it/**" .github/workflows/mac-and-linux.yml || broken "a prova do Mac com o Linux corre quando muda o tauri/$it (T21393)"
done
for it in mac-and-linux.sh mac-and-linux-inside.sh; do
  scripts/$it >/dev/null 2>&1
  [ $? = 2 ] || broken "a $it muda a rede, e recusa correr fora do CI (T21393)"
done
grep -lE 'far_away' "$yml" scripts/stage-host.sh scripts/build-app.sh scripts/pack-installer.sh scripts/pack-mac-app.sh scripts/pack-host.sh tauri/src-tauri/*.json tauri/src-tauri/*.nsh tauri/src-tauri/Cargo.toml && broken "a estrada entre duas máquinas do GitHub só existe na prova (T21393)"
grep -B1 '^compile_error!' tauri/host/examples/far_away.rs | grep -qxF '#[cfg(not(debug_assertions))]' || broken "a estrada entre duas máquinas não compila numa versão que se entrega (T21393)"
grep -nE 'mac-and-linux' "$yml" && broken "a prova do Mac com o Linux fica fora do ci-ok (T21393)"
grep -qxF '        options: ["", relay, open, direct]' .github/workflows/mac-and-linux.yml || broken "a prova do Mac com o Linux tem três maneiras de cair (T21393)"
scripts/two-houses.sh >/dev/null 2>&1
[ $? = 2 ] || broken "a prova das duas casas recusa correr fora do Windows do CI (T17135)"
[ "$(grep -E '^[[:space:]]*bind ' scripts/two-houses.caddy | tr -s '\t ' ' ')" = " bind 10.88.0.1" ] || broken "o servidor da prova só escuta na rede de mentira (T17135)"
grep -nEi 'NetFirewall|advfirewall|netsh' scripts/two-houses.* .github/workflows/two-houses.yml && broken "a prova das duas casas não mexe na firewall do Windows (T17135)"
in_job tauri-build "if: github.event_name == 'workflow_dispatch' && inputs.accounts != ''"
[ "$(scripts/ci-accounts.sh https://bridge.exemplo.com 2>/dev/null)" = "KIWIBRIDGE_ACCOUNTS=https://bridge.exemplo.com" ] || broken "o endereço do servidor entra no instalador do Windows (T15123)"
for wrong in '' http://bridge.exemplo.com https://bridge.exemplo.com/a $'https://bridge.exemplo.com\nPATH=/x' 'https://a b.com'; do
  scripts/ci-accounts.sh "$wrong" >/dev/null 2>&1 && broken "um endereço mal escrito não entra na compilação: $wrong (T15123)"
done
grep -rnE --include='*.yml' --include='*.sh' -e '--draft=false|gh release edit|draft: false' .github scripts | grep -v 'scripts/test-ci-rules.sh' && broken "nada no repositório publica uma release sozinho (T15123)"
in_job host "../scripts/check-test-role.sh linux"
in_job tauri-build "run: ../scripts/check-test-role.sh windows"
prints_job=$(job prints)
grep -q 'needs: \[changes, mac, tauri-smoke\]' <<<"$prints_job" || broken "o prints / pairs espera o mac (os prints do Mac) e o tauri (os do Windows)"
grep -qF "    if: \${{ !cancelled() && needs.tauri-smoke.result == 'success' && (needs.mac.outputs.prints == 'success' || (needs.mac.result == 'skipped' && needs.changes.outputs.mac == 'false')) }}" <<<"$prints_job" || broken "o prints / pairs roda quando os dois lados gravaram os prints, mesmo com um teste quebrado (T12063), ou quando o changes dispensou o Mac (T13062)"
grep -q 'scripts/ci-mac-prints.sh "$FROM" prints/mac' <<<"$prints_job" || broken "sem Mac no run, os pares usam os prints da última prova e dizem de quem são (T13062)"
grep -q 'side-by-side.py' <<<"$prints_job" || broken "o prints / pairs monta os pares com o scripts/side-by-side.py"

on_xcode=$(awk '/^  [a-z-]+:$/ { name = $1; sub(":", "", name) } /^    runs-on: xcode-27$/ { print name }' "$yml" | sort | tr '\n' ' ')
[ "$on_xcode" = "mac " ] || broken "um job só usa o xcode-27, que quase não tem vaga: o mac / tests and app (T12063): $on_xcode"
grep -q '^    runs-on: ubuntu-latest$' <<<"$(job static)" || broken "o repo / static roda num Linux, que tem vaga (T12023)"
grep -q 'swift' <<<"$(job static)" && broken "o repo / static não usa Swift: o que precisa dele fica no mac / tests and app (T12023)"
grep -q '^    runs-on: ubuntu-latest$' <<<"$(job prints)" || broken "o prints / pairs só cola imagens e roda num Linux: cada PR pede uma vaga de Mac, não duas (T12911)"
on_mac=$(awk '/^  [a-z-]+:$/ { name = $1; sub(":", "", name) } /^    runs-on: (macos|xcode)/ { print name }' "$yml" | sort | tr '\n' ' ')
[ "$on_mac" = "host-mac mac mac-english mac-prints " ] || broken "só quatro jobs pedem máquina de Mac: o mac / tests and app, e numa máquina comum o host / mac, o mac / prints e, só a pedido, o mac / english (T12911, T17159, T20106): $on_mac"
mac_job=$(job mac)
[ "$(grep -c 'DEVELOPER_DIR:' "$yml")" = 1 ] && grep -qE '^      DEVELOPER_DIR: /Applications/Xcode_[0-9.]+\.app/Contents/Developer$' <<<"$mac_job" || broken "o DEVELOPER_DIR vale só no mac / tests and app, e fixa o Xcode"
grep -qF '      prints: ${{ steps.prints_mac.outcome }}' <<<"$mac_job" || broken "o mac / tests and app diz ao prints / pairs se gravou os prints"
grep -q 'continue-on-error' <<<"$mac_job" && broken "nenhum passo do mac / tests and app esconde a falha com continue-on-error"
mac_step() {
  local after=$1 run=$2 got
  got=$(awk -v run="        run: $run" '
    /^      - / { cond = "" }
    /^        if: / { cond = $0; sub("^        if: ", "", cond) }
    $0 == run { print cond; exit }' <<<"$mac_job")
  [ "$got" = "\${{ !cancelled() && steps.$after.outcome == 'success' }}" ] || broken "o passo '$run' do mac / tests and app roda sempre que o $after passou, mesmo com outro passo vermelho: '$got'"
}
mac_step toolchain "swift format lint --strict -r Sources Tests"
mac_step toolchain scripts/test-format-rule.sh
mac_step toolchain "swift build"
mac_step build "swift test"
mac_step build scripts/prova-mac.sh
mac_step toolchain "scripts/smoke-app.sh 10"
mac_step app "scripts/prints-app.sh pairs"
mac_step app "scripts/pack-mac-app.sh build/to-print"
for id in toolchain build app app_packed app_kept prints_mac; do
  [ "$(grep -c "^        id: $id\$" <<<"$mac_job")" = 1 ] || broken "o mac / tests and app tem um passo só com o id $id"
done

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
trap 'rm -rf "$box"; [ -n "$whole" ] || exit 1' EXIT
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
if [ "$(ls "$box/out" 2>/dev/null | tr '\n' ' ')" != "Bridge_0.1.0_x64-setup.exe Bridge_0.1.0_x64-setup.exe.sha256 open-on-windows.md " ]; then
  echo "  - pack-installer devia deixar só o instalador, o .sha256 e o texto de como abrir: $(ls "$box/out" 2>/dev/null | tr '\n' ' ')"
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

mkdir -p "$box/bin" "$box/repo" "$box/api"
cat >"$box/bin/gh" <<'FAKE'
#!/usr/bin/env bash
[ -z "${GH_DOWN:-}" ] || exit 1
case $2 in */caches\?*) [ -z "${NO_CACHES:-}" ] || exit 1; echo "{\"actions_caches\":[{\"key\":\"${GH_KEPT:-}\"}]}"; exit ;; esac
name=${2#*name=}
name=${name%%&*}
if [ -f "$GH_API/$name" ]; then cat "$GH_API/$name"; else echo '{"artifacts":[]}'; fi
FAKE
chmod +x "$box/bin/gh"
in_repo() {
  git -C "$box/repo" -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false "$@"
}
commit() {
  mkdir -p "$box/repo/$(dirname "$1")"
  printf '%s\n' "$2" >"$box/repo/$1"
  in_repo add -A
  in_repo commit -qm "$1"
  in_repo rev-parse HEAD
}
prove() {
  local tree
  tree=$(in_repo rev-parse "$1^{tree}")
  jq -n --arg name "mac-tree-$tree" --argjson expired "${2:-false}" --argjson from "${3:-1}" \
    '{artifacts: [{name: $name, expired: $expired, workflow_run: {id: 77, repository_id: 1, head_repository_id: $from, head_sha: "abcdef1"}}]}' >"$box/api/mac-tree-$tree"
}
decide() {
  local want=$1 what=$2 got
  shift 2
  got=$(cd "$box/repo" && PATH="$box/bin:$PATH" GH_API="$box/api" GITHUB_REPOSITORY=x/y "$root/scripts/ci-mac-decide.sh" "$@" 2>/dev/null)
  if [ "$got" != "$want" ]; then
    echo "  - ci-mac-decide devia dizer '$want' e disse '$got': $what"
    failed=$((failed + 1))
  fi
}
root=$PWD
in_repo init -q
first=$(commit Sources/a.swift um)
decide true "o main sem prova nenhuma" push "$first"
prove "$first" true
decide true "a prova já venceu" push "$first"
prove "$first" false 2
decide true "a prova veio de um fork" push "$first"
prove "$first"
decide false "o main com o conteúdo idêntico ao que passou" push "$first"
GH_DOWN=1 decide true "o GitHub não respondeu" push "$first"
MAC_KEEPS=k1 GH_KEPT=k1 decide false "o main já guardou esta compilação" push "$first"
MAC_KEEPS=k1 GH_KEPT=k1-outra decide true "o main só guardou a de outras dependências" push "$first"
MAC_KEEPS=k1 NO_CACHES=1 decide false "sem resposta sobre o que está guardado, não gasta um Mac" push "$first"
windows=$(commit tauri/src/a.tsx dois)
decide false "desde a prova, só mudou o Windows" push "$windows"
decide false "um PR só do Windows" pull_request "$first" "$windows"
windows=$(commit tauri/src-tauri/b.rs tres)
decide false "dois commits só do Windows desde a prova" push "$windows"
in_repo mv Sources/a.swift tauri/a.rs
in_repo commit -qm muda
moved=$(in_repo rev-parse HEAD)
decide true "um arquivo saiu de Sources pra lista segura" push "$moved"
decide true "o mesmo, num PR" pull_request "$windows" "$moved"
after=$(commit tauri/src/c.tsx quatro)
decide true "a mudança do Mac não some atrás de um commit só do Windows" push "$after"
in_repo rm -q tauri/a.rs
in_repo commit -qm apaga
decide true "a comparação é com a prova, de uma vez" push "$(in_repo rev-parse HEAD)"
decide true "pedido à mão, antes de instalar" workflow_dispatch "$first"
REHEARSAL=false decide true "pedido à mão, com o Mac" workflow_dispatch "$first"
REHEARSAL=true decide false "um ensaio pedido à mão, sem Mac" workflow_dispatch "$first"
REHEARSAL=true decide true "só o pedido à mão pode ser ensaio: num push, não" push "$after"
REHEARSAL=true decide true "nem num PR" pull_request "$windows" "$moved"
decide true "um evento que ninguém previu" schedule "$first"
decide true "um commit que não existe" push 0000000000000000000000000000000000000000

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
app_commands() {
  local want=$1 what=$2 folder text
  shift 2
  local got=passa
  rm -rf "$box/build"
  while [ $# -gt 0 ]; do
    folder=$box/build/$1/0123456789abcdef/out text=$2
    shift 2
    mkdir -p "$folder"
    if [ -n "$text" ]; then echo "$text" >"$folder/allowed-commands.json"; fi
  done
  scripts/check-app-commands.sh "$box/build" >/dev/null 2>&1 || got=falha
  if [ "$got" != "$want" ]; then
    echo "  - check-app-commands devia dar '$want' e deu '$got': $what"
    failed=$((failed + 1))
  fi
}
none='{"commands":[],"has_app_acl":false}'
app_commands passa "o app não tem lista, e a janela não chama plugins" bridge-app "" tauri "$none" tauri-plugin-notification "$none"
app_commands falha "o app ganhou uma lista de permissões" bridge-app '{"commands":[],"has_app_acl":true}' tauri "$none"
app_commands falha "a janela ganhou um comando do Tauri" bridge-app "" tauri '{"commands":["plugin:event|listen"],"has_app_acl":false}'
app_commands falha "a janela ganhou um comando de plugin" bridge-app "" tauri "$none" tauri-plugin-notification '{"commands":["plugin:notification|notify"],"has_app_acl":false}'
app_commands falha "a opção não valeu" bridge-app "" tauri "" tauri-plugin-notification "$none"
app_commands falha "as pastas do build têm outro nome" bridge-app-0123 "" tauri "$none"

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

ends() {
  local want=$1 what=$2 file=$3 line got=passa
  grep -qx 'whole=' "$file" && [ "$(tail -n 1 "$file")" = "whole=yes" ] || got=falha
  while IFS= read -r line; do
    case $line in
      *"; [ -n \"\$whole\" ] || exit 1' EXIT") ;;
      "trap finish EXIT") [ "$(sed -n '/^finish() {$/,/^}$/p' "$file" | tail -n 2 | head -n 1)" = '  [ -n "$whole" ] || exit 1' ] || got=falha ;;
      *) got=falha ;;
    esac
  done < <(grep -E '^ *trap .*EXIT$' "$file")
  if [ "$got" != "$want" ]; then
    echo "  - o fim de um script devia dar $want e deu $got: $what"
    failed=$((failed + 1))
  fi
}
for file in $(grep -lE '^ *trap .*EXIT$' scripts/*.sh); do ends passa "$file só passa se chegar à última linha" "$file"; done
mkdir "$box/ends"
guard='[ -n "$whole" ] || exit 1'
printf '%s\n' 'whole=' "trap 'rm -rf x; $guard' EXIT" 'echo feito' 'whole=yes' >"$box/ends/good.sh"
printf '%s\n' 'whole=' 'finish() {' '  rm -rf x' "  $guard" '}' 'trap finish EXIT' 'whole=yes' >"$box/ends/good-finish.sh"
printf '%s\n' "trap 'rm -rf x' EXIT" 'echo feito' >"$box/ends/bare.sh"
printf '%s\n' 'whole=' "trap 'rm -rf x; $guard' EXIT" 'whole=yes' 'echo feito' >"$box/ends/early.sh"
printf '%s\n' 'whole=' 'finish() {' '  rm -rf x' '}' 'trap finish EXIT' 'whole=yes' >"$box/ends/bare-finish.sh"
printf '%s\n' 'whole=' "trap 'rm -rf x; $guard' EXIT" "  trap 'rm -rf y' EXIT" 'whole=yes' >"$box/ends/second.sh"
ends passa "um trap que olha o fim" "$box/ends/good.sh"
ends passa "uma função que olha o fim" "$box/ends/good-finish.sh"
ends falha "um trap que só arruma" "$box/ends/bare.sh"
ends falha "diz que acabou antes da última linha" "$box/ends/early.sh"
ends falha "uma função que só arruma" "$box/ends/bare-finish.sh"
ends falha "o segundo trap só arruma" "$box/ends/second.sh"

if [ "$failed" -gt 0 ]; then
  echo "test-ci-rules: $failed regra(s) do CI não se comportam como o AGENTS.md diz." >&2
  exit 1
fi
echo "test-ci-rules: o ci-ok, a escolha dos jobs do tauri e do Mac, a Tauri só no Windows, o pacote do instalador, a espera da página do smoke e o fim dos scripts seguem a regra."
whole=yes
