#!/usr/bin/env bash
set -euo pipefail
whole=
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "offline-mac: põe um claude imitado na pasta da pessoa e carrega em botões, só corre no CI." >&2; exit 2; }
cd "$(dirname "$0")/.."
half=${1:-}
export BRIDGE_LANGUAGE=pt
case "$half" in buttons | home) ;; *) echo "uso: scripts/offline-mac.sh buttons|home" >&2; exit 2 ;; esac
built="$PWD/build/app.noindex/Bridge.app"
fake="$PWD/tauri/target/debug/fake-claude"
windows="$PWD/tauri/target/debug/kb-prova"
claude="$HOME/.local/bin/claude"
shots="$PWD/build/prints"
ours="$HOME/Library/Application Support/KiwiBridge"
outside=https://github.com
most=${KB_OFFLINE_MOST:-15}
door=18443
step="preparar"
pid=
silent=
fail() {
  echo "offline-mac: em '$step', $1" >&2
  exit 1
}
[ "$half" = home ] || [ -x "$built/Contents/MacOS/KiwiBridge" ] || fail "falta o app. Monte antes: scripts/build-app.sh release"
[ -x "$fake" ] && [ -x "$windows" ] || fail "faltam os programas da prova: cargo build -p bridge-prova"
[ ! -e "$claude" ] || fail "já há um claude em $claude"
[ "$half" = home ] || [ ! -e "$ours/presets.json" ] || fail "a Bridge já foi usada aqui"
[ ! -e "$HOME/.ssh/config" ] || fail "já há um ~/.ssh/config"
was_new=yes
[ ! -e "$HOME/Bridge" ] || was_new=no
work=$(mktemp -d)
mkdir -p "$shots" "$(dirname "$claude")"
finish() {
  code=$?
  if [ "$code" != 0 ]; then
    screencapture -x "$shots/failed-offline-$half.png" || true
    tail -n 40 "$HOME/Library/Logs/Bridge/bridge.log" >&2 || true
    cat "$work/app.log" "$work/inside" >&2 2>/dev/null || true
  fi
  [ -z "$pid" ] || kill -9 "$pid" 2>/dev/null || true
  [ -z "$silent" ] || kill "$silent" 2>/dev/null || true
  rm -rf "${work:?}" "$claude" "$HOME/.ssh/config"
  [ -n "$whole" ] || exit 1
}
trap finish EXIT

cat >"$work/silent.py" <<'P'
import selectors, socket, sys
doors = selectors.DefaultSelector()
for name, port in (("accounts", int(sys.argv[2])), ("ssh", 0)):
    door = socket.create_server(("127.0.0.1", port))
    doors.register(door, selectors.EVENT_READ, name)
    with open(f"{sys.argv[1]}/{name}.port", "w") as said:
        said.write(str(door.getsockname()[1]))
held = []
while True:
    for ready, _ in doors.select():
        held.append(ready.fileobj.accept()[0])
        with open(f"{sys.argv[1]}/{ready.data}.knocked", "a") as said:
            said.write("x")
P
python3 "$work/silent.py" "$work" "$door" &
silent=$!
for _ in {1..50}; do [ ! -s "$work/ssh.port" ] || break; sleep 0.1; done
ssh_port=$(cat "$work/ssh.port") || fail "o servidor mudo não abriu"
knocks() { if [ -f "$work/$1.knocked" ]; then wc -c <"$work/$1.knocked" | tr -d ' '; else echo 0; fi; }

cat >"$work/only-here.sb" <<'P'
(version 1)
(allow default)
(deny network-outbound (remote ip "*:*"))
(allow network-outbound (remote ip "localhost:*"))
(allow process-exec (with no-sandbox) (literal "/usr/bin/screen"))
P
cut_off() { sandbox-exec -f "$work/only-here.sb" "$@"; }
reaches() { "$@" curl -s --max-time 10 -o /dev/null "$outside"; }

step="o corte corta"
reaches env || fail "antes do corte devia haver internet, e não há: a prova não provava nada"
! reaches cut_off || fail "com o corte, a internet continua a responder"
cut_off nc -z -w 5 127.0.0.1 "$door" || fail "o corte levou também o próprio Mac"
for _ in {1..50}; do [ "$(knocks accounts)" = 0 ] || break; sleep 0.1; done
[ "$(knocks accounts)" = 1 ] || fail "o servidor mudo não contou a ligação da prova"
rm "$work/accounts.knocked"

if [ "$half" = home ]; then
  step="trazer e levar pelo caminho de casa"
  swift build --product kb-prova
  prova="$(swift build --show-bin-path)/kb-prova"
  data="$work/prova"
  mkdir -p "$data/windows-home/projeto"
  echo "teste" >"$data/kb-prova.txt"
  cut_off "$prova" --data "$data" --fake "$fake" --prova "$windows" || fail "a prova de casa falhou sem internet"
  echo "offline-mac: aceitar uma pasta nova correu fora do corte, pelo screen."
  echo "offline-mac: sem internet, a prova de trazer e levar pelo caminho de casa passa inteira."
  whole=yes
  exit 0
fi

app="$work/Bridge.app"
cp -R "$built" "$app"
plutil -replace KBAccounts -string "https://127.0.0.1:$door" "$app/Contents/Info.plist"
(cd tauri && KIWIBRIDGE_ACCOUNTS="https://127.0.0.1:$door" CARGO_TARGET_DIR="$work/target" cargo build -p bridge-host --bin bridge-host --locked)
cp "$work/target/debug/bridge-host" "$app/Contents/MacOS/bridge-host"
codesign --force --sign - "$app/Contents/MacOS/bridge-host"
codesign --force --preserve-metadata=entitlements --sign - "$app"
mkdir -p "$HOME/.ssh"
printf 'Host *\n  HostName 127.0.0.1\n  Port %s\n' "$ssh_port" >"$HOME/.ssh/config"

cat >"$claude" <<P
#!/bin/sh
case " \$* " in
  *" --bg "*)
    if curl -s --max-time 5 -o /dev/null $outside; then echo saiu; else echo cortado; fi >>"$work/inside"
    ;;
esac
KB_FAKE_CLAUDE_HOME="\$HOME" exec "$fake" "\$@"
P
chmod +x "$claude"
swiftc -O scripts/press.swift -o "$work/press"
press() {
  "$work/press" "$pid" "$@" && return 0
  kill -0 "$pid" 2>/dev/null || fail "o app fechou sozinho antes de: $*"
  fail "não foi possível: $*"
}
agents() { "$claude" agents --json --all; }
field() { agents | python3 -c 'import json, sys; print("\n".join(str(a.get(sys.argv[1])) for a in json.load(sys.stdin)))' "$1"; }
count() { agents | python3 -c 'import json, sys; print(len(json.load(sys.stdin)))'; }
start() {
  sandbox-exec -f "$work/only-here.sb" "$app/Contents/MacOS/KiwiBridge" --section "$1" >>"$work/app.log" 2>&1 &
  pid=$!
  press says "$2"
  open "$app" || fail "não deu para trazer a Bridge para a frente"
  sleep 2
  open_now=$(pgrep -f "$app/Contents/MacOS/KiwiBridge" || true)
  [ "$open_now" = "$pid" ] || fail "devia haver uma só Bridge aberta, a do corte ($pid), e há: $open_now"
}
quit() {
  kill "$pid" 2>/dev/null || fail "o app fechou sozinho"
  for _ in {1..50}; do kill -0 "$pid" 2>/dev/null || { pid=; return 0; }; sleep 0.1; done
  fail "o app não fechou em 5 s"
}
began() { SECONDS=0; }
took() {
  echo "offline-mac: $step: $SECONDS s"
  [ "$SECONDS" -le "$most" ] || fail "levou $SECONDS s, e o máximo é $most: ficou à espera de quem não responde"
}

step="abrir a Bridge"
began
start agents "Entrar com GitHub"
took

step="tentar entrar na conta, e seguir sem ela"
SECONDS=0
press click "Entrar com GitHub"
press says "Ainda tentando"
screencapture -x "$shots/bridge-mac-first-waiting-$(git rev-parse --short=7 HEAD).png"
press click "Entrar depois"
echo "offline-mac: $step: $SECONDS s"
[ "$SECONDS" -lt 10 ] || fail "a pessoa ficou $SECONDS s sem poder seguir, e o máximo é 10"
[ "$(knocks accounts)" != 0 ] || fail "a entrada falhou sem chamar o servidor mudo: não prova nada"

step="a primeira pergunta"
began
press click "Sim, pode aceitar sozinha"
press gone "pode aceitar sozinha"
took

step="o convite para juntar outro computador"
press says "Junte outro computador para abrir agentes nele e mudá-los de um para o outro."
press gone "O Windows não responde."
[ "$(knocks ssh)" != 0 ] || fail "a Bridge não procurou o Windows: não prova nada"

step="abrir um agente"
began
press click "Novo agente no Mac"
press type "Mensagem inicial, opcional" "primeira conversa"
press click "Abrir"
press gone "Abre em segundo plano, sem janela."
[ "$(count)" = 1 ] || fail "devia haver um agente, e há $(count)"
name=$(field name)
session=$(field sessionId)
press says "$name"
took

step="enviar mensagem"
began
press click "Enviar mensagem ao agente $name"
press type "Mensagem" "segunda conversa"
press click "Enviar"
press says "Entregue."
took
talk=$(find "$HOME/.claude/projects" -name "$session.jsonl")
[ -f "$talk" ] || fail "não achei a conversa do agente"
for said in "primeira conversa" "segunda conversa"; do
  [ "$(grep '"type":"user"' "$talk" | grep -c "$said")" = 1 ] || fail "'$said' devia estar uma vez na conversa"
done

step="desligar tudo"
began
press click "Ponte"
press click "Desligar tudo"
press click "Desligar agora, sem esperar"
press says "1 agente estacionado no Mac"
took
[ "$(count)" = 0 ] || fail "devia ter saído da lista, e há: $(agents)"
[ -f "$talk" ] || fail "desligar apagou a conversa"

step="fechar, abrir e retomar"
quit
began
start bridge "1 agente estacionado no Mac"
press click "Retomar"
press gone "agente estacionado no Mac"
took
[ "$(count)" = 1 ] && [ "$(field sessionId)" = "$session" ] && [ "$(field pid)" != None ] || fail "devia ter voltado o mesmo agente, e há: $(agents)"
for said in "primeira conversa" "segunda conversa"; do
  [ "$(grep '"type":"user"' "$talk" | grep -c "$said")" = 1 ] || fail "depois de Retomar, '$said' devia estar uma vez na conversa"
done
quit

step="o corte chegou a quem a Bridge abre"
grep -q cortado "$work/inside" || fail "nenhum agente experimentou a internet"
! grep -q saiu "$work/inside" || fail "um agente aberto pela Bridge chegou à internet: nasceu fora do corte"
echo "offline-mac: $(wc -l <"$work/inside" | tr -d ' ') aberturas de agente experimentaram a internet, e nenhuma saiu."
echo "offline-mac: o ssh que não responde recebeu $(knocks ssh) ligações."
echo "offline-mac: sem internet, a Bridge abre, abre agentes, manda mensagens, desliga e retoma."
echo "offline-mac: o servidor de contas que não responde recebeu $(knocks accounts) ligações: a entrada desiste dele, e sem conta tudo o que é de casa funciona."
if [ "$was_new" = yes ]; then
  echo "offline-mac: aceitar uma pasta nova correu fora do corte: a Bridge usa o screen, que não trabalha dentro do sandbox-exec."
else
  echo "offline-mac: a pasta padrão já existia, e aceitar uma nova não se provou aqui."
fi
echo "offline-mac: NÃO PROVADO aqui: quem já entrou na conta, que no Mac pede o chip. Para esse caso, two-houses, no Windows e no Linux."
whole=yes
