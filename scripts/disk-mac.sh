#!/usr/bin/env bash
set -euo pipefail
whole=
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "disk-mac: monta um disco, abre janelas e copia o app para Aplicativos, só corre no CI." >&2; exit 2; }
cd "$(dirname "$0")/.."
from=${1:?disk-mac.sh PASTA}
sha=${SMOKE_SHA:-$(git rev-parse HEAD)}
sha=${sha:0:7}
unpacked=build/app.noindex/Bridge.app
disk=/Volumes/Bridge
installed=/Applications/Bridge.app
log="$HOME/Library/Logs/Bridge/bridge.log"
claude="$HOME/.local/bin/claude"
data="$HOME/Library/Application Support/KiwiBridge"
pid=
placed=
copied=
work=$(mktemp -d)
finish() {
  [ -z "$pid" ] || kill -9 "$pid" 2>/dev/null || true
  [ -z "$copied" ] || rm -rf "${installed:?}"
  [ -z "$placed" ] || rm -rf "${claude:?}" "${data:?}" "${HOME:?}/.claude"
  hdiutil detach -quiet -force "$disk" 2>/dev/null || true
  rm -rf "${work:?}"
  [ -n "$whole" ] || exit 1
}
trap finish EXIT
fail() {
  echo "disk-mac: $1" >&2
  mkdir -p build/prints
  screencapture -x build/prints/failed-disk.png || true
  tail -n 30 "$log" >&2 2>/dev/null || true
  exit 1
}
until_true() { for _ in {1..60}; do "$@" && return 0; sleep 0.25; done; return 1; }
press() { "$work/press" "$pid" "$@" || fail "não foi possível: $*"; }
agents() { "$claude" agents --json --all | python3 -c 'import json, sys; print(len(json.load(sys.stdin)))'; }
is_gone() { ! kill -0 "$pid" 2>/dev/null; }
signed_as() { codesign -dvvv "$1" 2>&1 | grep -E '^(CDHash|Identifier|Signature|TeamIdentifier)='; }
picture() { screencapture -x "build/prints/bridge-mac-$1-$sha.png" || fail "o screencapture não gravou $1"; }

[ ! -e "$disk" ] && [ ! -e "$installed" ] || fail "já há um $disk ou um $installed"
images=("$from"/Bridge_*.dmg)
[ "${#images[@]}" = 1 ] && [ -s "${images[0]}" ] || fail "devia haver um .dmg em $from"
[ -s "$from/open-on-mac.md" ] || fail "falta o texto de como abrir, ao lado do .dmg"
[ -s "$from/fake-claude" ] || fail "falta o claude imitado em $from"
for used in "$claude" "$HOME/.claude" "$data" "$log"; do
  [ ! -e "$used" ] || fail "esta máquina não está limpa: já há $used"
done
mkdir -p build/prints "$(dirname "$claude")"
cp "$from/fake-claude" "$work/fake-claude"
chmod +x "$work/fake-claude"
placed=1
printf '#!/bin/sh\nKB_FAKE_CLAUDE_HOME="$HOME" exec "%s" "$@"\n' "$work/fake-claude" >"$claude"
chmod +x "$claude"
swiftc -O scripts/open-at-login.swift -o "$work/open"
swiftc -O scripts/press.swift -o "$work/press"
export BRIDGE_LANGUAGE=pt
hdiutil attach -quiet "${images[0]}" || fail "o .dmg não monta"
[ "$(ls "$disk")" = $'Applications\nBridge.app' ] || fail "dentro do .dmg só devia haver a Bridge e Aplicativos: $(ls "$disk")"
[ "$(readlink "$disk/Applications")" = /Applications ] || fail "o atalho não leva a Aplicativos"
for part in "" /Contents/MacOS/bridge-host; do
  codesign --verify --deep --strict "$disk/Bridge.app$part" || fail "a assinatura do .dmg não confere: Bridge.app$part"
  [ "$(signed_as "$disk/Bridge.app$part")" = "$(signed_as "$unpacked$part")" ] || fail "o .dmg e o .zip não trazem o mesmo Bridge.app$part"
done
open "$disk"
sleep 4
picture disk

pid=$("$work/open" person "$disk/Bridge.app") || fail "a Bridge não abriu de dentro do .dmg"
press says "Arraste a Bridge para Aplicativos"
picture disk-asks
sleep 5
! pgrep -P "$pid" >/dev/null || fail "aberta de dentro do .dmg, a Bridge abriu outro programa: $(pgrep -lP "$pid")"
press gone "pode aceitar sozinha"
[ ! -e "$HOME/Library/Application Support/KiwiBridge" ] || fail "aberta de dentro do .dmg, a Bridge guardou coisas no Mac"
press click Fechar
until_true is_gone || fail "fechado o aviso, a Bridge continuou aberta"

copied=1
ditto "$disk/Bridge.app" "$installed"
hdiutil detach -quiet "$disk" || fail "o disco não saiu"
codesign --verify --deep --strict "$installed" || fail "a cópia perdeu a assinatura"
pid=$("$work/open" person "$installed") || fail "a cópia em Aplicativos não abriu"
press click "Sim, pode aceitar sozinha"
press gone "pode aceitar sozinha"
until_true grep -q "a Bridge abriu (pid $pid" "$log" || fail "a cópia em Aplicativos não começou a trabalhar"
[ "$(agents)" = 0 ] || fail "numa máquina limpa não devia haver agentes"
press says "Os agentes dos seus outros computadores aparecem aqui quando eles estiverem ligados."
press gone "O Windows não responde."

press click "Novo agente no Mac"
press type "Mensagem inicial, opcional" "o primeiro"
press click "Abrir"
press gone "Abre em segundo plano, sem janela."
[ "$(agents)" = 1 ] || fail "devia haver um agente, e há $(agents)"
press says "$("$claude" agents --json --all | python3 -c 'import json, sys; print(json.load(sys.stdin)[0]["name"])')"
picture disk-first-agent
kill "$pid"
until_true is_gone || fail "a cópia não fechou"
pid=
echo "disk-mac: o .dmg abre, traz o mesmo app do .zip, e de dentro dele a Bridge pede para ir para Aplicativos. Copiada para lá, com o disco já fora, abre o primeiro agente numa máquina limpa, só com cliques."
whole=yes
