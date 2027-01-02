#!/usr/bin/env bash
set -euo pipefail
whole=
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "downloaded-mac: copia o app para Aplicativos e carrega nos avisos do macOS, só corre no CI." >&2; exit 2; }
cd "$(dirname "$0")/.."
image=${1:?downloaded-mac.sh FICHEIRO.dmg}
disk=/Volumes/Bridge
installed=/Applications/Bridge.app
shots="$PWD/build/prints"
step="preparar"
copied=
work=$(mktemp -d)
mkdir -p "$shots"
finish() {
  [ -n "$whole" ] || screencapture -x "$shots/failed-downloaded.png" || true
  pkill -9 -f "$installed/Contents/MacOS/KiwiBridge" 2>/dev/null || true
  hdiutil detach -quiet -force "$disk" 2>/dev/null || true
  [ -z "$copied" ] || rm -rf "${installed:?}"
  rm -rf "${work:?}"
  [ -n "$whole" ] || exit 1
}
trap finish EXIT
fail() { echo "downloaded-mac: em '$step', $1" >&2; exit 1; }
picture() { screencapture -x "$shots/downloaded-$1.png" || fail "o screencapture não gravou $1"; }
pid_of() {
  local found
  for _ in {1..60}; do
    found=$(pgrep -n -x "$1" || true)
    [ -z "$found" ] || { echo "$found"; return 0; }
    sleep 0.5
  done
  return 1
}
bridge() { pgrep -n -f "$installed/Contents/MacOS/KiwiBridge" || true; }
cat >"$work/screen.swift" <<'P'
import CoreGraphics
import Foundation
let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
for one in windows {
    let box = one[kCGWindowBounds as String] as? [String: Double]
    guard (box?["Height"] ?? 0) > 150, let owner = one[kCGWindowOwnerName as String] as? String else { continue }
    print(owner)
}
P
on_screen() {
  for _ in {1..60}; do
    "$work/screen" | grep -qxE "$1" && return 0
    sleep 0.5
  done
  return 1
}
marked() { xattr -p com.apple.quarantine "$1" >/dev/null 2>&1; }

[ ! -e "$installed" ] && [ ! -e "$disk" ] || fail "já há uma Bridge nesta máquina"
swiftc -O scripts/press.swift -o "$work/press"
swiftc -O "$work/screen.swift" -o "$work/screen"
guard=$(spctl --status 2>&1 || true)
echo "downloaded-mac: a proteção do macOS diz: $guard"
if [ "$guard" != "assessments enabled" ]; then
  sudo spctl --global-enable || true
  guard=$(spctl --status 2>&1 || true)
  [ "$guard" = "assessments enabled" ] || fail "a máquina traz a proteção desligada e não a deixa ligar: $guard"
fi

step="baixar"
cp "$image" "$work/Bridge.dmg"
mark="0083;$(printf '%x' "$(date +%s)");Safari;$(uuidgen)"
xattr -w com.apple.quarantine "$mark" "$work/Bridge.dmg"
hdiutil attach -quiet "$work/Bridge.dmg" || fail "o .dmg marcado não monta"
copied=1
ditto "$disk/Bridge.app" "$installed"
hdiutil detach -quiet "$disk" || fail "o disco não saiu"
marked "$installed" && echo "downloaded-mac: a cópia já trouxe a marca do .dmg" || xattr -r -w com.apple.quarantine "$mark" "$installed"
marked "$installed" || fail "a cópia ficou sem a marca: nada disto provava coisa alguma"
if spctl --assess --type execute "$installed" 2>"$work/assess"; then fail "o macOS aceita a app sem perguntar"; fi
cat "$work/assess"

step="abrir, e o macOS recusar"
open "$installed" >"$work/open" 2>&1 &
notice=$(pid_of CoreServicesUIAgent) || fail "o macOS não mostrou aviso nenhum"
"$work/press" "$notice" says "Bridge" || fail "o aviso não fala da Bridge"
on_screen CoreServicesUIAgent || fail "o aviso não chegou a aparecer na tela"
sleep 1
picture 1-refused
[ -z "$(bridge)" ] || fail "a Bridge abriu por trás do aviso"
"$work/press" "$notice" click "Done" || fail "o aviso não fecha com Done"
sleep 2
[ -z "$(bridge)" ] && [ -d "$installed" ] || fail "fechado o aviso, a Bridge devia estar fechada e em Aplicativos"

step="Ajustes do Sistema, Privacidade e Segurança"
open "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Security"
settings=$(pid_of "System Settings") || fail "os Ajustes não abriram"
"$work/press" "$settings" says "Bridge" || fail "não há aviso sobre a Bridge"
picture 2-settings
"$work/press" "$settings" click "Open Anyway" || fail "não há um botão Open Anyway"
sleep 3
picture 3-open-anyway
notice=$(pid_of CoreServicesUIAgent) || fail "depois de Open Anyway, o macOS não perguntou nada"
"$work/press" "$notice" click "Open Anyway" || fail "a segunda pergunta não traz Open Anyway"
asks="coreautha|SecurityAgent|LocalAuthenticationRemoteService"
for _ in {1..60}; do
  opened=$(bridge)
  [ -z "$opened" ] || break
  ! "$work/screen" | grep -qxE "$asks" || break
  sleep 0.5
done
sleep 1
picture 4-after
opened=$(bridge)
if [ -z "$opened" ]; then
  echo "downloaded-mac: na tela estão: $("$work/screen" | sort -u | tr '\n' ' ')"
  "$work/screen" | grep -qxE "$asks" || fail "a Bridge não abriu, e não há na tela nenhum pedido de senha"
  "$work/press" 1 escape || true
  sleep 2
  picture 5-password-cancelled
  [ -z "$(bridge)" ] || fail "cancelada a senha, a Bridge abriu"
  echo "downloaded-mac: com a marca de baixada, o macOS recusa a Bridge, Done não a deita fora, e Ajustes oferece Open Anyway. A seguir pergunta outra vez e pede a senha de um administrador, que a máquina do GitHub não dá: a primeira janela depois disso fica por provar."
else
  "$work/press" "$opened" says "Bridge" || fail "a Bridge abriu sem janela"
  picture 5-first-window
  echo "downloaded-mac: com a marca de baixada, o macOS recusa a Bridge, Done não a deita fora, e com Open Anyway ela abre até à primeira janela. Nada se desligou na proteção do sistema."
fi
whole=yes
