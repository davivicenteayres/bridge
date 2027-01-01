#!/usr/bin/env bash
set -euo pipefail
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "buttons-mac: põe um claude imitado na pasta da pessoa e carrega em botões, só corre no CI." >&2; exit 2; }
cd "$(dirname "$0")/.."
app="$PWD/build/app.noindex/Bridge.app"
fake="$PWD/tauri/target/debug/fake-claude"
claude="$HOME/.local/bin/claude"
shots="$PWD/build/prints"
step="abrir"
pid=
fail() {
  echo "buttons-mac: em '$step', $1" >&2
  exit 1
}
[ -x "$app/Contents/MacOS/KiwiBridge" ] || fail "falta o app. Monte antes: scripts/build-app.sh release"
[ -x "$fake" ] || fail "falta o claude imitado: cargo build -p bridge-prova"
[ ! -e "$claude" ] || fail "já há um claude em $claude"
[ ! -e "$HOME/.claude" ] || fail "já há uma pasta do Claude"
[ ! -e "$HOME/Library/Application Support/KiwiBridge/presets.json" ] || fail "a Bridge já foi usada aqui"
work=$(mktemp -d)
mkdir -p "$shots" "$(dirname "$claude")"
finish() {
  code=$?
  if [ "$code" != 0 ]; then
    screencapture -x "$shots/failed-buttons.png" || true
    tail -n 30 "$HOME/Library/Logs/Bridge/bridge.log" >&2 || true
  fi
  [ -z "$pid" ] || kill -9 "$pid" 2>/dev/null || true
  rm -rf "${work:?}" "$claude"
}
trap finish EXIT
printf '#!/bin/sh\nKB_FAKE_CLAUDE_HOME="$HOME" exec "%s" "$@"\n' "$fake" >"$claude"
chmod +x "$claude"
swiftc -O scripts/press.swift -o "$work/press"
press() { "$work/press" "$pid" "$@" || fail "não foi possível: $*"; }
agents() { "$claude" agents --json --all; }
field() { agents | python3 -c 'import json, sys; print("\n".join(str(a.get(sys.argv[1])) for a in json.load(sys.stdin)))' "$1"; }
count() { agents | python3 -c 'import json, sys; print(len(json.load(sys.stdin)))'; }

open -n "$app" --args --section agents
for _ in {1..50}; do
  pid=$(pgrep -n -f "Contents/MacOS/KiwiBridge --section agents" || true)
  [ -z "$pid" ] || break
  sleep 0.1
done
[ -n "$pid" ] || fail "o app não abriu"

step="responder à pergunta da primeira vez"
press click "Sim, pode aceitar sozinha"
press gone "pode aceitar sozinha"

step="+ Agente, e cancelar"
press click "Novo agente no Mac"
press says "Abre em segundo plano, sem janela."
press click "Cancelar"
press gone "Abre em segundo plano, sem janela."
[ "$(count)" = 0 ] || fail "cancelar abriu um agente"

step="+ Agente"
press click "Novo agente no Mac"
press type "Mensagem inicial, opcional" "primeira conversa"
press click "Abrir"
press gone "Abre em segundo plano, sem janela."
[ "$(count)" = 1 ] || fail "devia haver um agente, e há $(count)"
name=$(field name)
session=$(field sessionId)
press says "$name"

step="enviar mensagem"
press click "Enviar mensagem ao agente $name"
press type "Mensagem" "segunda conversa"
press click "Enviar"
press says "Entregue."
talk=$(find "$HOME/.claude/projects" -name "$session.jsonl")
[ -f "$talk" ] || fail "não achei a conversa do agente"
for said in "primeira conversa" "segunda conversa"; do
  [ "$(grep '"type":"user"' "$talk" | grep -c "$said")" = 1 ] || fail "'$said' devia estar uma vez na conversa"
done

step="parar, e cancelar"
press click "Parar o agente $name"
press says "Parar o agente $name?"
press click "Cancelar"
[ "$(field state)" != stopped ] && [ "$(count)" = 1 ] || fail "cancelar parou o agente"

step="parar"
press click "Parar o agente $name"
press click "Parar"
press gone "$name"
[ "$(count)" = 0 ] || fail "o agente devia ter saído da lista"
[ -f "$talk" ] || fail "parar apagou a conversa"

step="fechar"
kill "$pid"
for _ in {1..50}; do kill -0 "$pid" 2>/dev/null || break; sleep 0.1; done
! kill -0 "$pid" 2>/dev/null || fail "o app não fechou em 5 s"
pid=
echo "buttons-mac: na app que vai para as pessoas, abrir, escrever e parar fazem o que dizem, e cancelar não faz nada."
