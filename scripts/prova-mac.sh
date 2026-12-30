#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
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
for home in mac-home windows-home; do
    mkdir -p "$data/$home/projeto"
    (
        cd "$data/$home/projeto"
        export KB_FAKE_CLAUDE_HOME="$data/$home"
        echo | "$fake" --settings '{}' >/dev/null
        "$fake" --bg --name alheio "oi" >/dev/null
    )
done
echo "teste" >"$data/kb-prova.txt"
others() {
    for home in mac-home windows-home; do KB_FAKE_CLAUDE_HOME="$data/$home" "$fake" agents --json --all; done
}
before=$(others)

"$prova" --data "$data" --fake "$fake" --prova "$windows" || fail "a prova falhou"
[ "$(others)" = "$before" ] || fail "um agente alheio mudou, ou ficou um agente da prova"

(cd "$data/mac-home/projeto" && KB_FAKE_CLAUDE_HOME="$data/mac-home" "$fake" --bg --name a-meio "[kb:ocupado]" >/dev/null)
if said=$("$prova" --data "$data" --fake "$fake" --prova "$windows"); then
    fail "começou com um agente alheio a trabalhar"
fi
grep -qF "há um agente a meio de um trabalho no Mac (a-meio)" <<<"$said" || fail "parou por outro motivo: $said"
grep -qF "nada foi aberto" <<<"$said" || fail "não disse que nada foi aberto"
[ -z "$(ls "$data/windows-home/kb-prova" | grep -v '^elo$')" ] || fail "ficaram pastas da prova no Windows"

if [ -n "${CI:-}" ]; then
    mkdir -p "$root/bin"
    printf '#!/bin/sh\necho "2.1.358 (Claude Code)"\n' >"$root/bin/claude"
    chmod +x "$root/bin/claude"
    trap 'rm -rf "$root" "$HOME/kb-prova-ci"' EXIT
    if said=$(PATH="$root/bin:$PATH" "$prova" --real --data "$HOME/kb-prova-ci" --windows 'C:\Users\dev\kb-prova'); then
        fail "o modo real passou sem Windows"
    fi
    grep -qF "não alcancei o Windows" <<<"$said" || fail "o modo real parou por outro motivo: $said"
    grep -qF "nada foi aberto" <<<"$said" || fail "o modo real não disse que nada foi aberto"
fi
echo "prova-mac: a prova passa, e os agentes alheios ficam como estavam."
