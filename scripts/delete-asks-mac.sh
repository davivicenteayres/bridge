#!/usr/bin/env bash
set -euo pipefail
whole=
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "delete-asks-mac: abre a caixa do macOS e carrega em teclas, só corre no CI." >&2; exit 2; }
cd "$(dirname "$0")/.."
built="${KB_SWAPPED_APP:-$PWD/build/app.noindex/Bridge.app}"
data="$HOME/Library/Application Support/KiwiBridge"
shots="$PWD/build/prints"
step="preparar"
pid=
fail() {
  echo "delete-asks-mac: em '$step', $1" >&2
  exit 1
}
[ -x "$built/Contents/MacOS/KiwiBridge" ] || fail "falta o app. Monte antes: scripts/build-app.sh release"
[ -x "$built/Contents/MacOS/bridge-host" ] || fail "o app não traz o bridge-host"
work=$(mktemp -d)
heard="$work/heard"
mkdir -p "$shots"
: >"$heard"
finish() {
  code=$?
  if [ "$code" != 0 ] || [ -z "$whole" ]; then
    screencapture -x "$shots/failed-delete-asks.png" || true
    cat "$heard" >&2 || true
    tail -n 30 "$HOME/Library/Logs/Bridge/bridge.log" >&2 || true
  fi
  [ -z "$pid" ] || kill -9 "$pid" 2>/dev/null || true
  rm -rf "${work:?}" "$data"
  [ -n "$whole" ] || exit 1
}
trap finish EXIT

app="$work/Bridge.app"
cp -R "$built" "$app"
cat >"$app/Contents/MacOS/bridge-host" <<P
#!/usr/bin/python3
import json, sys
def say(line):
    print(json.dumps(line), flush=True)
def machine(number, system, is_you):
    return {"number": number, "since": 1700000000, "saysItIs": system, "machine": f"{number:02x}" * 32, "isYou": is_you, "isLoose": False,
            "isForgotten": False, "enteredByCode": False, "isLinkedToYou": True}
account = {"hasNoOwner": False, "deletion": None, "notDelivered": [], "links": [], "machines": [machine(1, "mac", True), machine(2, "windows", False)],
           "deletesNow": False, "mayCancel": False}
say({"ready": {"version": 1}})
say({"you": {"machine": "01" * 32, "name": "Ensaio", "provider": "github", "photo": None, "hasAccountPhoto": False, "usesAccountPhoto": False}})
say({"computers": []})
for line in sys.stdin:
    said = json.loads(line)
    if "wants" not in said:
        continue
    what = said["wants"]["what"]
    with open("$heard", "a") as file:
        file.write(json.dumps(what) + "\n")
    ended = {"account": account} if what == "account" else "noRoad"
    say({"news": {"errand": said["wants"]["errand"], "what": {"ended": ended}}})
P
plutil -replace KBAccounts -string "https://contas.invalid" "$app/Contents/Info.plist"
codesign --force --sign - "$app/Contents/MacOS/bridge-host"
codesign --force --preserve-metadata=entitlements --sign - "$app"

swiftc -O scripts/press.swift -o "$work/press"
cat >"$work/screen.swift" <<'P'
import CoreGraphics
import Foundation
let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
print(Set(windows.compactMap { $0[kCGWindowOwnerName as String] as? String }).sorted().joined(separator: "\n"))
P
swiftc -O "$work/screen.swift" -o "$work/screen"
press() {
  "$work/press" "$pid" "$@" && return 0
  kill -0 "$pid" 2>/dev/null || fail "o app fechou sozinho antes de: $*"
  fail "não foi possível: $*"
}
asked_to_delete() { grep -q deleteAccount "$heard"; }

step="abrir a Bridge com uma conta inventada"
bundle=$(defaults read "$app/Contents/Info" CFBundleIdentifier)
rm -rf "$data"
mkdir -p "$data/computers"
echo '{}' >"$data/computers/computers.json"
defaults delete "$bundle" >/dev/null 2>&1 || true
defaults write "$bundle" aceitaAvisos -bool true
open -n --env BRIDGE_LANGUAGE=pt "$app" --args --section agents
for _ in {1..50}; do
  pid=$(pgrep -n -f "Contents/MacOS/KiwiBridge --section agents" || true)
  [ -z "$pid" ] || break
  sleep 0.1
done
[ -n "$pid" ] || fail "o app não abriu"
press click "Perfil"
press says "Ensaio"
press click "Apagar…"
press says "Antes, este Mac confirma que é você"
screencapture -x "$shots/delete-asks-sheet.png"
"$work/screen" | LC_ALL=C sort >"$work/before"

step="pedir para apagar, com a caixa do macOS aberta"
press click "Entrar de novo e marcar"
sleep 2
! asked_to_delete || fail "o pedido de apagar seguiu antes de alguém confirmar"
press says "Esperando você confirmar."
box=
for _ in {1..50}; do
  box=$("$work/screen" | LC_ALL=C sort | LC_ALL=C comm -13 "$work/before" -)
  [ -z "$box" ] || break
  sleep 0.2
done
screencapture -x "$shots/delete-asks-box.png"
! asked_to_delete || fail "o pedido de apagar seguiu antes de alguém confirmar"
[ -n "$box" ] || fail "nenhuma janela do macOS apareceu a pedir a confirmação"
echo "delete-asks-mac: quem abriu a caixa foi: $box"

step="cancelar"
"$work/press" "$pid" escape
press gone "Esperando você confirmar."
sleep 3
! asked_to_delete || fail "cancelada a confirmação, o pedido de apagar seguiu"
press says "Ensaio"
press says "Apagar a conta"
screencapture -x "$shots/delete-asks-cancelled.png"
grep -q account "$heard" || fail "a conta inventada nunca foi pedida: a prova não provava nada"
echo "delete-asks-mac: com a conta e o servidor imitados, apagar a conta abre a caixa verdadeira do macOS, e cancelá-la não pede nada ao servidor. Ninguém pôs o dedo nem a senha: aceitar fica por provar."
whole=yes
