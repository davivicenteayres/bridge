#!/usr/bin/env bash
set -euo pipefail
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "disk-mac: monta um disco, abre janelas e copia o app para Aplicativos, só corre no CI." >&2; exit 2; }
cd "$(dirname "$0")/.."
from=${1:?disk-mac.sh PASTA}
sha=${SMOKE_SHA:-$(git rev-parse HEAD)}
sha=${sha:0:7}
unpacked=build/app.noindex/Bridge.app
disk=/Volumes/Bridge
installed=/Applications/Bridge.app
log="$HOME/Library/Logs/Bridge/bridge.log"
pid=
copied=
work=$(mktemp -d)
finish() {
  [ -z "$pid" ] || kill -9 "$pid" 2>/dev/null || true
  [ -z "$copied" ] || rm -rf "${installed:?}"
  hdiutil detach -quiet -force "$disk" 2>/dev/null || true
  rm -rf "${work:?}"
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
has_window() { [ "$("$work/open" windows "$pid")" != 0 ]; }
is_gone() { ! kill -0 "$pid" 2>/dev/null; }
signed_as() { codesign -dvvv "$1" 2>&1 | grep -E '^(CDHash|Identifier|Signature|TeamIdentifier)='; }
picture() { screencapture -x "build/prints/bridge-mac-$1-$sha.png" || fail "o screencapture não gravou $1"; }

[ ! -e "$disk" ] && [ ! -e "$installed" ] || fail "já há um $disk ou um $installed"
images=("$from"/Bridge_*.dmg)
[ "${#images[@]}" = 1 ] && [ -s "${images[0]}" ] || fail "devia haver um .dmg em $from"
[ -s "$from/open-on-mac.md" ] || fail "falta o texto de como abrir, ao lado do .dmg"
mkdir -p build/prints
swiftc -O scripts/open-at-login.swift -o "$work/open"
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
until_true "$work/open" says "$pid" "Arraste a Bridge para Aplicativos" || fail "aberta de dentro do .dmg, a Bridge não pediu para ir para Aplicativos"
picture disk-asks
! grep -q "a Bridge abriu (pid $pid" "$log" 2>/dev/null || fail "aberta de dentro do .dmg, a Bridge começou a trabalhar"
"$work/open" press "$pid" Fechar || fail "não deu para fechar o aviso"
until_true is_gone || fail "fechado o aviso, a Bridge continuou aberta"

copied=1
ditto "$disk/Bridge.app" "$installed"
hdiutil detach -quiet "$disk" || fail "o disco não saiu"
codesign --verify --deep --strict "$installed" || fail "a cópia perdeu a assinatura"
pid=$("$work/open" person "$installed") || fail "a cópia em Aplicativos não abriu"
until_true has_window || fail "a cópia em Aplicativos não mostrou a janela"
until_true grep -q "a Bridge abriu (pid $pid" "$log" || fail "a cópia em Aplicativos não começou a trabalhar"
picture disk-installed
kill "$pid"
until_true is_gone || fail "a cópia não fechou"
pid=
echo "disk-mac: o .dmg abre, traz o mesmo app do .zip, e de dentro dele a Bridge pede para ir para Aplicativos. Copiada para lá, abre e trabalha com o disco já fora."
