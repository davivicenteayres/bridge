#!/usr/bin/env bash
set -euo pipefail
whole=
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "update-alive-mac: troca o app em Aplicativos e põe um claude imitado na pasta da pessoa, só corre no CI." >&2; exit 2; }
cd "$(dirname "$0")/.."
[ $# = 3 ] || { echo "update-alive-mac.sh APP_DE_ANTES APP_NOVO CLAUDE_IMITADO" >&2; exit 2; }
old=$1
now=$2
fake=$3
sha=${SMOKE_SHA:-$(git rev-parse HEAD)}
sha=${sha:0:7}
installed=/Applications/Bridge.app
data="$HOME/Library/Application Support/KiwiBridge"
log="$HOME/Library/Logs/Bridge/bridge.log"
claude="$HOME/.local/bin/claude"
bundle=com.kiwiinit.kiwibridge
pid=
ready=
work=$(mktemp -d)
step="preparar"
finish() {
  [ -z "$pid" ] || kill -9 "$pid" 2>/dev/null || true
  pkill -9 -f "$work/fake-claude" 2>/dev/null || true
  [ -z "$ready" ] || { rm -rf "${installed:?}" "${data:?}" "${claude:?}"; defaults delete "$bundle" >/dev/null 2>&1 || true; }
  rm -rf "${work:?}"
  [ -n "$whole" ] || exit 1
}
trap finish EXIT
fail() {
  echo "update-alive-mac: em '$step', $1" >&2
  mkdir -p build/prints
  screencapture -x build/prints/failed-update-alive.png || true
  tail -n 40 "$log" >&2 2>/dev/null || true
  exit 1
}
until_true() { for _ in {1..120}; do "$@" && return 0; sleep 0.25; done; return 1; }
press() { "$work/press" "$pid" "$@" || fail "não foi possível: $*"; }
is_gone() { ! kill -0 "$pid" 2>/dev/null; }
picture() { screencapture -x "build/prints/bridge-mac-$1-$sha.png" || fail "o screencapture não gravou $1"; }
listed() { "$claude" agents --json --all; }
count_is() { [ "$(listed | python3 -c 'import json, sys; print(len(json.load(sys.stdin)))')" = "$1" ]; }
name_of() { listed | python3 -c 'import json, sys; print(json.load(sys.stdin)[int(sys.argv[1])]["name"])' "$1"; }
lives() {
  listed | python3 -c '
import json, subprocess, sys
for one in sorted(json.load(sys.stdin), key=lambda one: one["id"]):
    since = subprocess.run(["ps", "-o", "lstart=", "-p", str(one.get("pid", 0))], capture_output=True, text=True).stdout.strip()
    print(one["name"], one["sessionId"], one["state"], one.get("pid"), since or "morto")'
}
talks() { (cd "$work/home/.claude/projects" && find . -type f | sort | while read -r file; do shasum -a 256 "$file"; done); }
files() { (cd "$data" && shasum -a 256 presets.json game-history.json computers/computers.json); }
same() { [ "$2" = "$3" ] || fail "$1. Devia ser:"$'\n'"$2"$'\n'"E é:"$'\n'"$3"; echo "  ok  $1"; }
open_agent() {
  press click "Novo agente no Mac"
  press type "Mensagem inicial, opcional" "conversa $1"
  press click "Abrir"
  press gone "Abre em segundo plano, sem janela."
  until_true count_is "$1" || fail "devia haver $1 agente(s)"
}
only_stays() {
  listed | python3 -c '
import json, sys
all = {one["name"]: one.get("pid") for one in json.load(sys.stdin)}
sys.exit(not (all.get(sys.argv[1]) and not all.get(sys.argv[2])))' "$1" "$2"
}

for used in "$installed" "$data" "$claude"; do [ ! -e "$used" ] || fail "já há $used"; done
[ -x "$old/Contents/MacOS/KiwiBridge" ] && [ -x "$now/Contents/MacOS/KiwiBridge" ] || fail "faltam os dois apps"
ready=1
mkdir -p build/prints "$data/computers" "$work/home" "$(dirname "$claude")"
cp "$fake" "$work/fake-claude"
chmod +x "$work/fake-claude"
printf '#!/bin/sh\nKB_FAKE_CLAUDE_LIVES=1 KB_FAKE_CLAUDE_HOME="%s" exec "%s" "$@"\n' "$work/home" "$work/fake-claude" >"$claude"
chmod +x "$claude"
cp Tests/shared/kept/mac/presets/2.json "$data/presets.json"
cp Tests/shared/kept/mac/history/1.json "$data/game-history.json"
cp Tests/shared/kept/host/computers/1.json "$data/computers/computers.json"
chmod 700 "$data" "$data/computers"
chmod 600 "$data/computers/computers.json"
defaults write "$bundle" aceitaAvisos -bool true
swiftc -O scripts/open-at-login.swift -o "$work/open"
swiftc -O scripts/press.swift -o "$work/press"
export BRIDGE_LANGUAGE=pt

step="a versão de antes, com dois agentes abertos pela janela"
ditto "$old" "$installed"
pid=$("$work/open" person "$installed") || fail "a Bridge não abriu"
open_agent 1
open_agent 2
stays=$(name_of 0)
goes=$(name_of 1)
press says "$stays"
press says "$goes"
picture alive-before
before=$(lives)
! grep -q morto <<<"$before" || fail "os agentes imitados já não viviam antes de atualizar: $before"
echo "$before"
talked=$(talks)
[ "$(wc -l <<<"$talked" | tr -d " ")" = 2 ] || fail "deviam estar guardadas duas conversas, e estão: $talked"
kept=$(files)
program=$(shasum -a 256 <"$installed/Contents/MacOS/KiwiBridge")

step="a versão nova por cima, com a Bridge aberta"
ditto "$now" "$work/Bridge.app"
mv "$installed" "$work/old.app"
mv "$work/Bridge.app" "$installed"
kill -0 "$pid" 2>/dev/null || fail "trocado o app, a Bridge aberta caiu"
same "os agentes são os mesmos processos" "$before" "$(lives)"
kill "$pid"
until_true is_gone || fail "a Bridge de antes não fechou"
same "fechada a de antes, os agentes são os mesmos processos" "$before" "$(lives)"
same "as conversas estão iguais" "$talked" "$(talks)"
same "presets, histórico e computadores juntados estão iguais" "$kept" "$(files)"
[ "$old" = "$now" ] || [ "$program" != "$(shasum -a 256 <"$installed/Contents/MacOS/KiwiBridge")" ] || fail "o programa é o mesmo"

step="a versão nova aberta"
pid=$("$work/open" person "$installed") || fail "a Bridge nova não abriu"
press says "$stays"
press says "$goes"
press says "Novo agente no Mac"
picture alive-after
press click "Presets"
press says "Docs"
picture alive-presets
press click "Histórico"
press says "docs-1"
picture alive-history
same "com a nova aberta, os agentes são os mesmos processos" "$before" "$(lives)"
same "com a nova aberta, as conversas estão iguais" "$talked" "$(talks)"
same "com a nova aberta, os dados estão iguais" "$kept" "$(files)"

step="a versão nova manda nos agentes da de antes"
press click "Agentes"
press click "Parar o agente $goes"
press click "Parar"
until_true only_stays "$stays" "$goes" || fail "devia parar só $goes: $(lives)"
echo "update-alive-mac: o app trocado com a Bridge aberta não para agentes, não muda conversas, presets, histórico nem computadores juntados, e a nova abre logo a funcionar."
whole=yes
