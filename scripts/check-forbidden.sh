#!/bin/bash
set -uo pipefail
cd "$(dirname "$0")/.." || exit 2
for folder in Sources Tests; do
    [ -d "$folder" ] || { echo "check-forbidden: a pasta $folder não existe; nada foi conferido." >&2; exit 2; }
done
found=0
report() {
    while IFS= read -r spot; do
        [ -n "$spot" ] || continue
        echo "  - $spot: $1"
        found=$((found + 1))
    done
}
for token in '@unchecked Sendable' 'nonisolated(unsafe)' '@preconcurrency' 'swift-format-ignore'; do
    report "$token" < <(grep -rnF --include='*.swift' -e "$token" Sources Tests | cut -d: -f1,2)
done
report "try!" < <(grep -rnE --include='*.swift' -e '(^|[^A-Za-z0-9_])try!' Sources Tests | cut -d: -f1,2)
report "as!" < <(grep -rnE --include='*.swift' -e '(^|[^A-Za-z0-9_])as!' Sources Tests | cut -d: -f1,2)
report "Any" < <(grep -rnw --include='*.swift' -e 'Any' Sources Tests | cut -d: -f1,2)
for token in 'LocalizedStringKey' 'LocalizedStringResource' 'AttributedString(markdown'; do
    report "$token lê Markdown num texto já montado, e um nome que vem de outro computador vira link; escreva Text(words), ou Text(\"… \\(Text(nome).bold())\")" < <(grep -rnF --include='*.swift' -e "$token" Sources | cut -d: -f1,2)
done
report "waitUntilExit no teste (use TestProcess.run)" < <(grep -rnF --include='*.swift' -e 'waitUntilExit' Tests | grep -v '/TestProcess\.swift:' | cut -d: -f1,2)
report "relógio no teste (meça com WallClock.time e compare com WallClock.slowRunner)" < <(grep -rnF --include='*.swift' -e 'ContinuousClock' Tests | grep -v '^Tests/TestSupport/' | cut -d: -f1,2)
where="Sources e Tests"
if [ -d tauri ]; then
    where="Sources, Tests e tauri"
    rust() { grep -rn --include='*.rs' --exclude-dir=target --exclude-dir=node_modules --exclude-dir=gen "$@" tauri | cut -d: -f1,2; }
    screen() { grep -rn --include='*.ts' --include='*.tsx' --exclude-dir=dist --exclude-dir=node_modules --exclude-dir=target "$@" tauri | cut -d: -f1,2; }
    report "atributo que cala o compilador ou o clippy" < <(rust -E -e '#!?\[[^]]*(allow|expect)[[:space:]]*\(')
    report "rustfmt::skip" < <(rust -F -e 'rustfmt::skip')
    report "unsafe (só o tauri/win-sys pode)" < <(rust -w -e 'unsafe' | grep -v '^tauri/win-sys/')
    winsys=tauri/win-sys/Cargo.toml
    if [ -f "$winsys" ]; then
        for lint in 'undocumented_unsafe_blocks = "deny"' 'multiple_unsafe_ops_per_block = "deny"' 'unsafe_op_in_unsafe_fn = "deny"'; do
            grep -qF "$lint" "$winsys" || report "o tauri/win-sys perdeu o lint $lint" <<< "$winsys:0"
        done
        grep -qE '^workspace[[:space:]]*=[[:space:]]*true' "$winsys" && report "o tauri/win-sys herda os lints do workspace, que proíbem unsafe" <<< "$winsys:0"
    fi
    app=tauri/src-tauri/src
    if [ -d "$app" ]; then
        setups=$(find "$app" -name '*.rs' -print0 | sort -z | while IFS= read -r -d '' file; do
            sed -E -e 's/"([^"\\]|\\.)*"//g' -e 's|//.*$||' "$file" | grep -noE -e '\.setup[[:space:]]*\(' | cut -d: -f1 | sed "s|^|$file:|"
        done)
        if [ "$(grep -c . <<< "$setups")" -gt 1 ]; then
            report "mais de um .setup( no app: o Builder do Tauri só roda o último; junte os app.manage(...) num .setup só" <<< "$setups"
        fi
        report "NoElo no app: fora do --demo o Mac é lido pelo elo (mac_view::mac_source), nunca pelo NoElo" < <(grep -rnw --include='*.rs' -e 'NoElo' "$app" | cut -d: -f1,2)
    fi
    capabilities=tauri/src-tauri/capabilities
    if ! grep -rqsF 'core:event' "$capabilities" && ! grep -rqsF 'core:default' "$capabilities"; then
        report "@tauri-apps/api/event: a janela não tem a permissão core:event, então o listen é negado; mande do núcleo por um Channel" < <(screen -F -e '@tauri-apps/api/event')
    fi
    report "porta de depuração do WebView2 no app: a Bridge nunca abre a porta, e o trace de fluidez mede de dentro da página" < <(grep -rnF --include='*.rs' --include='*.ts' --include='*.tsx' --include='*.json' --exclude-dir=target --exclude-dir=node_modules --exclude-dir=dist -e 'remote-debugging' tauri/src tauri/src-tauri tauri/core | cut -d: -f1,2)
    report "@tauri-apps/plugin-notification: o aviso de build sai só do núcleo (build_alert.rs); a página não tem a permissão nem o pacote" < <(screen -F -e '@tauri-apps/plugin-notification')
    report "setInterval fora do lookWhileShown: uma olhada periódica tem de pausar com a janela escondida na bandeja (tauri/src/shell/looking.ts)" < <(screen -F -e 'setInterval' | grep -v -e '^tauri/src/shell/looking.ts:' -e '\.test\.tsx\?:')
    report "canto, cor, tamanho de texto ou fonte solta no CSS: use um token de tauri/src/design/tokens.css" < <(grep -rnE --include='*.css' --exclude-dir=node_modules --exclude-dir=dist -e '#[0-9a-fA-F]{3,8}\b|\b(rgba?|hsla?)\(|border-radius:[[:space:]]*[0-9]|font-size:[[:space:]]*[0-9]|font-family:[[:space:]]*[^v[:space:]]' tauri/src | grep -v '^tauri/src/design/' | cut -d: -f1,2)
    for token in '@ts-ignore' '@ts-expect-error' '@ts-nocheck' 'oxlint-disable' 'eslint-disable'; do
        report "$token" < <(screen -F -e "$token")
    done
fi
if [ -e .git ]; then
    private=$(git ls-files -- ':(glob,icase)**/AGENTS.local.md') || { echo "check-forbidden: o git não respondeu; nada foi conferido." >&2; exit 2; }
    report "o AGENTS.local.md é só deste computador e nunca entra no git" <<< "$private"
fi
if [ "$found" -gt 0 ]; then
    echo "check-forbidden: $found uso(s) do que o AGENTS.md proíbe. JSON vira struct Decodable; estado entre threads vai num Mutex." >&2
    exit 1
fi
echo "check-forbidden: nada proibido em $where"
