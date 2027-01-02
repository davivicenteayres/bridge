#!/usr/bin/env bash
set -euo pipefail
whole=
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "join-mac: abre o navegador e a caixa do macOS, e carrega em teclas: só corre no CI." >&2; exit 2; }
cd "$(dirname "$0")/.."
built="${KB_SWAPPED_APP:-$PWD/build/app.noindex/Bridge.app}"
data="$HOME/Library/Application Support/KiwiBridge"
shots="$PWD/build/prints"
step="preparar"
pid=
fail() {
  echo "join-mac: em '$step', $1" >&2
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
    screencapture -x "$shots/failed-join.png" || true
    cut -c1-400 "$heard" >&2 || true
    tail -n 30 "$HOME/Library/Logs/Bridge/bridge.log" >&2 || true
  fi
  [ -z "$pid" ] || kill -9 "$pid" 2>/dev/null || true
  pkill -x Safari 2>/dev/null || true
  rm -rf "${work:?}" "$data"
  [ -n "$whole" ] || exit 1
}
trap finish EXIT

app="$work/Bridge.app"
cp -R "$built" "$app"
cat >"$app/Contents/MacOS/bridge-host" <<P
#!/usr/bin/python3
import base64, json, queue, struct, sys, threading, time, zlib
if "--logins" in sys.argv:
    print(json.dumps({"logins": ["github", "google"]}), flush=True)
    sys.exit(0)
MINE, THEIRS, BRIDGE = "01" * 32, "02" * 32, "ab" * 16
HERE, THERE = "482915", "730264"
lock, answers, typed, numbers = threading.Lock(), {}, {}, iter(range(1, 1000))
def say(line):
    with lock:
        print(json.dumps(line), flush=True)
def news(errand, what):
    say({"news": {"errand": errand, "what": what}})
def notes(what):
    with lock, open("$heard", "a") as file:
        file.write(json.dumps(what) + "\n")
def asks(errand, what):
    number = next(numbers)
    answers[number] = queue.Queue()
    say({"asks": {"number": number, "errand": errand, "what": what}})
    answer = answers[number].get()
    notes({"asked": list(what)[0], "answer": list(answer)[0] if isinstance(answer, dict) else answer})
    return answer
def picture():
    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
    line = b"\0" + bytes([255, 122, 0]) * 64 + bytes([0, 90, 255]) * 64
    head = struct.pack(">IIBBBBB", 128, 128, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(line * 128)) + chunk(b"IEND", b"")
def you(pixels):
    say({"you": {"machine": MINE, "name": "Pessoa de Teste", "provider": "google", "photo": pixels, "hasAccountPhoto": pixels is not None, "usesAccountPhoto": pixels is not None}})
def machine(number, system, is_you):
    return {"number": number, "since": int(time.time()) - 60 * number, "saysItIs": system, "machine": MINE if is_you else None, "isYou": is_you,
            "isLoose": False, "isForgotten": False, "enteredByCode": False, "isLinkedToYou": False}
def enter(errand, what):
    news(errand, {"openPage": {"url": "https://contas.invalid/go/" + "5a" * 32}})
    time.sleep(4)
    state["in"] = True
    you(None)
    news(errand, {"ended": {"entered": {"name": "Pessoa de Teste"}}})
    say({"accountPhoto": {"number": 1, "kind": "png", "bytes": base64.b64encode(picture()).decode()}})
def card(identity, role, orders, confirms, salt):
    return {"identity": identity, "role": role, "orders": orders, "confirms": confirms, "salt": base64.b64encode(bytes([salt]) * 32).decode()}
def join(errand, what):
    typed[errand] = queue.Queue()
    orders = asks(None, {"makeOrderKey": {"of": MINE}}) if "orders" not in state else state["orders"]
    confirms = asks(errand, {"makeConfirmKey": {"bridge": BRIDGE}})
    if "bytes" not in orders or "bytes" not in confirms:
        return news(errand, {"ended": {"notDone": "noKey"}})
    state["orders"] = orders
    news(errand, "waitsForOther")
    time.sleep(4)
    other = {"number": 2, "since": int(time.time()) - 120, "saysItIs": "windows", "enteredByCode": False}
    news(errand, {"met": {"number": HERE, "secondsLeft": 300, "with": other}})
    number = typed[errand].get()
    if number is None:
        return
    if number != THERE:
        return news(errand, {"ended": {"notDone": "wrongNumber"}})
    ours = card(MINE, "controls", orders["bytes"], {"enclave": confirms["bytes"]}, 5)
    theirs = card(THEIRS, "controls", orders["bytes"], {"hello": base64.b64encode(b"\x09" * 70).decode()}, 6)
    joining = {"session": base64.b64encode(b"\x07" * 32).decode(), "isSideA": True, "ours": ours, "theirs": theirs}
    accepted = asks(errand, {"acceptJoin": {"bridge": BRIDGE, "joining": joining}})
    if "bytes" in accepted:
        return news(errand, {"ended": {"joined": {"machine": THEIRS}}})
    news(errand, {"ended": {"notDone": "notAccepted" if accepted == "nothing" else "noKey"}})
state = {"in": False}
say({"ready": {"version": 1}})
say({"computers": []})
for line in sys.stdin:
    said = json.loads(line)
    if "answers" in said:
        answers[said["answers"]["number"]].put(said["answers"]["answer"])
    elif "openedPhoto" in said:
        pixels = said["openedPhoto"]["pixels"]
        notes({"photo": pixels is not None})
        you(pixels)
    elif "typed" in said:
        notes({"typed": said["typed"]["number"]})
        typed[said["typed"]["errand"]].put(said["typed"]["number"])
    elif "givesUp" in said:
        errand = said["givesUp"]["errand"]
        notes("gaveUp")
        if errand in typed:
            typed[errand].put(None)
        news(errand, {"ended": "givenUp"})
    elif "wants" in said:
        errand, what = said["wants"]["errand"], said["wants"]["what"]
        notes({"wants": what})
        if isinstance(what, dict) and "login" in what:
            threading.Thread(target=enter, args=(errand, what), daemon=True).start()
        elif what == "join":
            threading.Thread(target=join, args=(errand, what), daemon=True).start()
        elif what == "account" and state["in"]:
            news(errand, {"ended": {"account": {"hasNoOwner": False, "deletion": None, "notDelivered": [], "links": [], "deletesNow": False, "mayCancel": False,
                                                "machines": [machine(1, "mac", True), machine(2, "windows", False)]}}})
        elif what == "account":
            news(errand, {"ended": {"notDone": "notInAnAccount"}})
        else:
            news(errand, {"ended": "noRoad"})
P
chmod +x "$app/Contents/MacOS/bridge-host"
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
cat >"$work/colors.swift" <<'P'
import AppKit
guard let image = NSImage(contentsOfFile: CommandLine.arguments[1])?.tiffRepresentation.flatMap(NSBitmapImageRep.init(data:)) else { exit(2) }
var orange = 0, blue = 0
for y in 0..<image.pixelsHigh {
    for x in 0..<image.pixelsWide {
        guard let color = image.colorAt(x: x, y: y)?.usingColorSpace(.sRGB) else { continue }
        let (r, g, b) = (color.redComponent, color.greenComponent, color.blueComponent)
        if r > 0.9, (0.38...0.58).contains(g), b < 0.25 { orange += 1 }
        if r < 0.25, (0.25...0.45).contains(g), b > 0.9 { blue += 1 }
    }
}
print("laranja \(orange), azul \(blue)")
exit(orange > 300 && blue > 300 ? 0 : 1)
P
swiftc -O "$work/colors.swift" -o "$work/colors"
press() {
  "$work/press" "$pid" "$@" && return 0
  kill -0 "$pid" 2>/dev/null || fail "o app fechou sozinho antes de: $*"
  fail "não foi possível: $*"
}
steps() {
  for at in 0 1 2 3; do
    names=("Achou o computador" "Trocou as chaves" "Conferiu os números" "Abriu a ponte")
    press both "${names[at]}" "${*:at+1:1}"
  done
}
in_front() { open "$app" && sleep 1; }
asked() { grep -q "$1" "$heard"; }

step="abrir a Bridge sem conta"
bundle=$(defaults read "$app/Contents/Info" CFBundleIdentifier)
rm -rf "$data"
mkdir -p "$data/computers"
echo '{}' >"$data/computers/computers.json"
defaults delete "$bundle" >/dev/null 2>&1 || true
defaults write "$bundle" aceitaAvisos -bool true
pkill -x Safari 2>/dev/null || true
open -n --env BRIDGE_LANGUAGE=pt "$app" --args --section agents
for _ in {1..50}; do
  pid=$(pgrep -n -f "Contents/MacOS/KiwiBridge --section agents" || true)
  [ -z "$pid" ] || break
  sleep 0.1
done
[ -n "$pid" ] || fail "o app não abriu"
press click "Perfil"
press says "Entrar com o GitHub"
press says "Entrar com o Google"
screencapture -x "$shots/join-mac-1-enter.png"

step="entrar com o Google, pelo navegador"
press click "Entrar com o Google"
for _ in {1..75}; do
  ! pgrep -x Safari >/dev/null || break
  sleep 0.2
done
pgrep -x Safari >/dev/null || fail "o navegador não abriu"
asked '"login": {"with": "google"}' || fail "o botão do Google não pediu a entrada com o Google"
press keeps "Apelido" "Pessoa de Teste"
pkill -x Safari || true
in_front
press says "Entrou com o Google"
for _ in {1..50}; do
  ! asked '"photo": true' || break
  sleep 0.2
done
asked '"photo": true' || fail "o app não abriu a foto da conta"
sleep 1
screencapture -x "$shots/join-mac-2-profile.png"
"$work/colors" "$shots/join-mac-2-profile.png" || fail "o Perfil não mostra a foto da conta"

step="juntar, e desistir a meio"
press click "Ponte"
press below "Juntar computador" "Nenhum outro computador ainda"
press says "no outro também"
press says "O número deste computador: 4 8 2 9 1 5"
steps feito feito agora "por fazer"
screencapture -x "$shots/join-mac-3-numbers.png"
press click "Cancelar"
press says "Nenhum outro computador ainda"
asked gaveUp || fail "ao desistir, o outro lado não ficou a saber"

step="um número errado"
press below "Juntar computador" "Nenhum outro computador ainda"
press says "O número deste computador: 4 8 2 9 1 5"
press type "Digite o número que aparece no outro" 730265
press click "Continuar"
press says "Os números não são iguais. Nada foi ligado."
steps feito feito falhou "por fazer"
screencapture -x "$shots/join-mac-4-wrong.png"
! asked acceptJoin || fail "com o número errado, a Bridge pediu a confirmação da pessoa"

step="o número certo, com a caixa do macOS aberta"
press click "Tentar de novo"
press says "O número deste computador: 4 8 2 9 1 5"
"$work/screen" | LC_ALL=C sort >"$work/before"
press type "Digite o número que aparece no outro" 730264
press click "Continuar"
box=
for _ in {1..50}; do
  box=$("$work/screen" | LC_ALL=C sort | LC_ALL=C comm -13 "$work/before" -)
  [ -z "$box" ] || break
  sleep 0.2
done
screencapture -x "$shots/join-mac-5-box.png"
echo "join-mac: quem abriu a caixa foi: $box"
[ "$box" = coreautha ] || fail "a caixa do macOS não apareceu"
press says "Confirme com o Touch ID"
! asked acceptJoin || fail "a Bridge respondeu antes de alguém confirmar"

step="cancelar a caixa"
"$work/press" "$pid" escape
press says "Você não confirmou"
steps feito feito feito falhou
screencapture -x "$shots/join-mac-6-cancelled.png"
asked '"asked": "acceptJoin", "answer": "nothing"' || fail "cancelada a caixa, a Bridge devia dizer que ninguém confirmou"
echo "join-mac: pelos botões da Bridge do Mac, entrar com o Google abre o navegador e mostra o nome e a foto; desistir, errar e cancelar a caixa verdadeira do macOS param a animação no passo certo, e nada fica junto. A conta, o servidor e o outro computador são imitados. Ninguém pôs o dedo nem a senha: acabar de juntar fica por provar."
whole=yes
