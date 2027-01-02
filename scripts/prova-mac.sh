#!/usr/bin/env bash
set -euo pipefail
whole=
cd "$(dirname "$0")/.."
root=$(mktemp -d)
trap 'rm -rf "$root"; [ -n "$whole" ] || exit 1' EXIT
fail() {
    echo "prova-mac: $1" >&2
    exit 1
}

(cd tauri && cargo build -p bridge-prova --locked)
swift build --product kb-prova
fake="$PWD/tauri/target/debug/fake-claude"
windows="$PWD/tauri/target/debug/kb-prova"
prova="$(swift build --show-bin-path)/kb-prova"

data="$root/prova"
mkdir -p "$data" "$root/alheio" "$data/windows-home/projeto"
echo "teste" >"$data/kb-prova.txt"
on() {
    local home=$1 folder=$2
    shift 2
    (cd "$folder" && KB_FAKE_CLAUDE_HOME="$data/$home" "$fake" "$@")
}
others() { for home in mac-home windows-home; do on "$home" "$root" agents --json --all; done; }
prove() { "$prova" --data "$data" --fake "$fake" --prova "$windows"; }
stops_with() {
    local want=$1 said
    if said=$(prove); then fail "devia parar: $want"; fi
    grep -qF "$want" <<<"$said" || fail "parou por outro motivo: $said"
    grep -qF "nada foi aberto" <<<"$said" || fail "não disse que nada foi aberto"
}
for place in "mac-home $root/alheio" "windows-home $data/windows-home/projeto"; do
    read -r home folder <<<"$place"
    mkdir -p "$data/$home"
    echo | on "$home" "$folder" --settings '{}' >/dev/null
    on "$home" "$folder" --bg --name alheio "[kb:ocupado]" >/dev/null
done
before=$(others)

said=$(prove | tee /dev/stderr) || fail "a prova falhou com agentes alheios a trabalhar"
grep -qF "a pasta padrão era nova: a confiança foi pedida, e só dessa vez" <<<"$said" || fail "numa pasta padrão nova, a Bridge não pediu a confiança"
[ "$(others)" = "$before" ] || fail "um agente alheio mudou, ou ficou um agente da prova"

opened=$(on mac-home "$root/alheio" --bg --name que-acaba "oi")
id=$(on mac-home "$root" agents --json --all | python3 -c 'import json,sys; print([a["id"] for a in json.load(sys.stdin) if a["name"] == "que-acaba"][0])') || fail "não abri o agente que acaba: $opened"
(sleep 3 && on mac-home "$root" stop "$id" >/dev/null) &
said=$(prove) || fail "um agente alheio que parou sozinho não é culpa da prova: $said"
wait
grep -qF "AVISO  um agente alheio parou no Mac durante a prova, sem ordem dela: que-acaba, $id" <<<"$said" || fail "não avisou que um agente alheio parou: $said"
on mac-home "$root" rm "$id" >/dev/null

echo | on mac-home "$data" --settings '{}' >/dev/null
on mac-home "$data" --bg --name intruso "oi" >/dev/null
before=$(others)
stops_with "há um agente que esta prova não abriu na pasta dela, ou de outra prova, no Mac (intruso"
[ "$(others)" = "$before" ] || fail "mexeu no agente que estava na pasta dela"
if said=$(lockf -k "$data/prova.lock" "$prova" --data "$data" --fake "$fake" --prova "$windows"); then fail "duas provas ao mesmo tempo"; fi
grep -qF "há outra prova a correr" <<<"$said" || fail "não viu a outra prova: $said"
[ -z "$(ls "$data/windows-home/kb-prova" | grep -v '^elo$')" ] || fail "ficaram pastas da prova no Windows"

if [ -n "${CI:-}" ]; then
    mkdir -p "$root/bin"
    printf '#!/bin/sh\necho "2.1.358 (Claude Code)"\n' >"$root/bin/claude"
    chmod +x "$root/bin/claude"
    crossings="$HOME/Library/Application Support/KiwiBridge/crossings"
    trap 'rm -rf "$root" "$HOME/kb-prova-ci" "$crossings/kb-prova-ci.json"; [ -n "$whole" ] || exit 1' EXIT
    real_stops_with() {
        local want=$1 said
        if said=$(PATH="$root/bin:$PATH" "$prova" --real --data "$HOME/kb-prova-ci" --windows 'C:\Users\dev\kb-prova'); then
            fail "o modo real devia parar: $want"
        fi
        grep -qF "$want" <<<"$said" || fail "o modo real parou por outro motivo: $said"
        grep -qF "nada foi aberto" <<<"$said" || fail "o modo real não disse que nada foi aberto"
    }
    real_stops_with "não alcancei o Windows"
    mkdir -p "$crossings"
    echo '{}' >"$crossings/kb-prova-ci.json"
    real_stops_with "há 1 agente(s) que a Bridge atravessou e ainda não voltaram"
fi
echo "prova-mac: a prova passa, e os agentes alheios ficam como estavam."
whole=yes
