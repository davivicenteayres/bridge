#!/usr/bin/env bash
set -euo pipefail
whole=
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "quiet-mac: abre o app e põe um agente de fora na pasta dele, só corre no CI." >&2; exit 2; }
cd "$(dirname "$0")/.."
app="$PWD/build/app.noindex/Bridge.app"
data="$HOME/Library/Application Support/KiwiBridge"
crossings="$data/crossings"
ours=$crossings
[ -e "$data" ] || ours=$data
session=
fake="${1:?quiet-mac.sh CLAUDE_IMITADO}"
claude="$HOME/.local/bin/claude"
pid=
step="preparar"
fail() {
  echo "quiet-mac: em '$step', $1" >&2
  mkdir -p build/prints
  screencapture -x build/prints/failed-quiet.png || true
  pmset -g assertions >&2 || true
  tail -n 30 "$HOME/Library/Logs/Bridge/bridge.log" >&2 || true
  exit 1
}
[ -x "$app/Contents/MacOS/KiwiBridge" ] || fail "falta o app. Monte antes: scripts/build-app.sh release"
[ -s "$fake" ] || fail "falta o claude imitado em $fake"
[ ! -e "$claude" ] || fail "já há um claude em $claude"
[ ! -e "$crossings" ] || fail "a Bridge já tem agentes de fora aqui"
work=$(mktemp -d)
finish() {
  [ -z "$pid" ] || kill -9 "$pid" 2>/dev/null || true
  rm -rf "${work:?}" "${ours:?}" "$claude"
  [ -n "$whole" ] || exit 1
}
trap finish EXIT
start() {
  open -n --env BRIDGE_LANGUAGE=pt "$app" --args --section agents
  pid=
  for _ in {1..50}; do
    pid=$(pgrep -n -f "Contents/MacOS/KiwiBridge --section agents" || true)
    [ -z "$pid" ] || return 0
    sleep 0.1
  done
  fail "o app não abriu"
}
quit() {
  kill "$pid" 2>/dev/null || fail "o app fechou sozinho"
  for _ in {1..50}; do kill -0 "$pid" 2>/dev/null || { pid=; return 0; }; sleep 0.1; done
  fail "o app não fechou em 5 s"
}
mine() {
  local all=$pid next=$pid
  while next=$(pgrep -P "$(tr '\n' ',' <<<"$next" | sed 's/,$//')" || true) && [ -n "$next" ]; do all="$all"$'\n'"$next"; done
  echo "$all"
}
doors() { sudo lsof -nP -iTCP -sTCP:LISTEN -F pcn | awk '/^c/ { who = substr($0, 2) } /^n/ { print who, substr($0, 2) }' | sort -u; }
of_bridge() { sudo lsof -nP -a -p "$(mine | paste -sd, -)" -iTCP -sTCP:LISTEN 2>/dev/null || true; }
holds() { pmset -g assertions | grep "pid $pid(" | grep -q 'PreventUserIdleSystemSleep.*Bridge: 1 agente veio de outro computador'; }
any_hold() { pmset -g assertions | grep -q 'Bridge: .* de outro computador'; }
within() { for _ in $(seq 1 "$1"); do "$2" && return 0; kill -0 "$pid" 2>/dev/null || fail "o app fechou sozinho"; sleep 1; done; return 1; }
free() { ! holds; }
arrives() {
  mkdir -p "$crossings"
  python3 - "$work/one.json" "$session" <<'P'
import json, sys
agent = {"handle": "b1", "sessionID": sys.argv[2], "pid": 4242, "project": "side-project", "macFolder": "/Users/dev/code/side-project",
         "tab": "side-project-b1", "neverLeaves": False, "windowsFolder": "C:\\Users\\dev\\code\\side-project"}
with open(sys.argv[1], "w") as kept:
    json.dump({"agent": agent, "phase": "arrived", "startedAt": "2027-01-01T12:00:00Z", "arrivedAt": "2027-01-01T12:01:00Z",
               "done": [], "files": [], "moved": [], "warnings": []}, kept)
P
  mv "$work/one.json" "$crossings/$session.json"
}

mkdir -p "$(dirname "$claude")" "$work/project"
cp "$fake" "$work/fake-claude"
chmod +x "$work/fake-claude"
printf '#!/bin/sh\nKB_FAKE_CLAUDE_HOME="%s" exec "%s" "$@"\n' "$work" "$work/fake-claude" >"$claude"
chmod +x "$claude"
(cd "$work/project" && echo | "$claude" --settings "{}" >/dev/null) || fail "o claude imitado não confiou na pasta"
(cd "$work/project" && "$claude" --bg --name b1 "olá" >/dev/null) || fail "o claude imitado não abriu o agente"
field() { "$claude" agents --json --all | python3 -c 'import json, sys; print(json.load(sys.stdin)[0][sys.argv[1]])' "$1"; }
session=$(field sessionId)

step="nenhuma porta nova"
python3 -c 'import socket, time; s = socket.create_server(("127.0.0.1", 0)); print(s.getsockname()[1], flush=True); time.sleep(600)' >"$work/port" &
control=$!
for _ in {1..50}; do [ ! -s "$work/port" ] || break; sleep 0.1; done
doors | grep -q ":$(cat "$work/port")$" || fail "o lsof não viu uma porta aberta de propósito: a prova não provava nada"
kill "$control"
wait "$control" 2>/dev/null || true
doors >"$work/before"
start
for _ in {1..30}; do
  kill -0 "$pid" 2>/dev/null || fail "o app fechou sozinho"
  seen=$(of_bridge)
  [ -z "$seen" ] || fail "a Bridge abriu uma porta: $seen"
  sleep 1
done
doors >"$work/after"
new=$(comm -13 "$work/before" "$work/after")
[ -z "$new" ] || ! grep -qi 'kiwi\|bridge\|ssh\|claude' <<<"$new" || fail "há portas novas com a Bridge aberta: $new"
[ -z "$new" ] || echo "quiet-mac: portas novas de outros programas da máquina, que não são da Bridge: $new"

step="sem agente de fora, o Mac pode dormir"
! any_hold || fail "sem nenhum agente de fora, a Bridge já não deixava o Mac dormir"

step="com um agente de fora, o Mac não dorme"
arrives
within 60 holds || fail "com um agente de fora, o pmset não mostra a Bridge a segurar o Mac"

step="o agente parou, e o Mac pode dormir"
"$claude" stop "$(field id)" >/dev/null
[ -e "$crossings/$session.json" ] || fail "parar o agente apagou o registo dele"
within 90 free || fail "o agente parou e a Bridge continua a segurar o Mac"
"$claude" --resume "$session" --bg >/dev/null || fail "o agente não voltou a abrir"
within 60 holds || fail "o agente voltou a trabalhar e a Bridge não segura o Mac"

step="o agente voltou, e o Mac pode dormir"
rm "$crossings/$session.json"
within 60 free || fail "o agente voltou e a Bridge continua a segurar o Mac"

step="fechada com um agente de fora, a Bridge não segura o Mac"
arrives
within 60 holds || fail "com o agente outra vez de fora, o pmset não mostra a Bridge a segurar o Mac"
quit
! any_hold || fail "a Bridge fechou e o Mac continua sem poder dormir"
echo "quiet-mac: a Bridge não abre porta nenhuma, só segura o Mac enquanto há um agente de fora, e larga-o quando ele volta ou quando ela fecha."
whole=yes
