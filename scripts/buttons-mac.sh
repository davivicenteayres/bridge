#!/usr/bin/env bash
set -euo pipefail
whole=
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
  [ -n "$whole" ] || exit 1
}
trap finish EXIT
printf '#!/bin/sh\nKB_FAKE_CLAUDE_HOME="$HOME" exec "%s" "$@"\n' "$fake" >"$claude"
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
  open -n --env BRIDGE_LANGUAGE=pt "$app" --args --section "$1"
  pid=
  for _ in {1..50}; do
    pid=$(pgrep -n -f "Contents/MacOS/KiwiBridge --section $1" || true)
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
saved() { grep -q "\"$1\"" "$HOME/Library/Application Support/KiwiBridge/presets.json"; }
kept() { [ "$(defaults read "$bundle" "$1" 2>/dev/null)" = "$2" ] || fail "'$1' devia ter ficado '$2'"; }
settings_left() { { defaults read "$1" 2>/dev/null || true; } | tr -d '{}[:space:]'; }
bundle=$(defaults read "$app/Contents/Info" CFBundleIdentifier)

start agents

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
press gone "Parar o agente $name?"
[ "$(field state)" != stopped ] && [ "$(count)" = 1 ] || fail "cancelar parou o agente"

step="parar"
press click "Parar o agente $name"
press click "Parar"
press gone "Parar o agente $name"
[ "$(count)" = 0 ] || fail "o agente devia ter saído da lista"
[ -f "$talk" ] || fail "parar apagou a conversa"

step="criar e salvar um preset"
press click "Presets"
press click "Novo preset"
press keeps "Nome" "Novo preset"
press type "Nome" "Ensaio"
! saved "Ensaio" || fail "o nome foi guardado antes de Salvar"
press click "Salvar"
press gone "não salvo"
saved "Ensaio" || fail "Salvar não guardou o preset"

step="sair com um preset por salvar, e continuar"
press type "Nome" "Outro nome"
press click "Agentes"
press says "Descartar as alterações em Ensaio?"
press click "Continuar editando"
press keeps "Nome" "Outro nome"

step="sair com um preset por salvar, e descartar"
press click "Agentes"
press click "Descartar"
press says "Novo agente no Mac"
press click "Presets"
press keeps "Nome" "Ensaio"
! saved "Outro nome" || fail "descartar guardou a mudança"

step="modo e movimento"
press click "Ajustes"
press click "Escuro"
press chosen "Escuro"
press click "Reduzido"
press chosen "Reduzido"
kept theme.mode dark
kept appearance.motion reduzido

step="fechar e abrir de novo"
quit
start settings
press chosen "Escuro"
press chosen "Reduzido"

step="apagar um preset"
press click "Presets"
press click "Ensaio, *"
press click "Apagar"
press says "Apagar o preset Ensaio?"
press click "Cancelar"
press gone "Apagar o preset Ensaio?"
saved "Ensaio" || fail "cancelar apagou o preset"
press click "Apagar"
press says "Apagar o preset Ensaio?"
press click "Apagar"
press gone "Ensaio"
! saved "Ensaio" || fail "o preset continua guardado"

step="dois agentes, para desligar"
press click "Agentes"
for said in "sou o primeiro" "sou o segundo"; do
  before=$(count)
  press click "Novo agente no Mac"
  press type "Mensagem inicial, opcional" "$said"
  press click "Abrir"
  press gone "Abre em segundo plano, sem janela."
  [ "$(count)" = $((before + 1)) ] || fail "devia haver mais um agente, e há $(count)"
done
both=$(field sessionId | sort)
first=$(field sessionId | head -n 1)
awake() { agents | python3 -c 'import json, sys; print(sum("pid" in a for a in json.load(sys.stdin)))'; }
nobody_stopped() { [ "$(awake)" = 2 ] && [ ! -e "$parked" ] || fail "$1"; }
parked="$HOME/Library/Application Support/KiwiBridge/game-mode/mac-parked.json"
nobody_stopped "os dois deviam estar ligados, sem diário"

step="desligar tudo, e cancelar"
press click "Ponte"
press click "Desligar tudo"
press says "traz cada um de volta de onde parou."
press click "Cancelar"
press gone "traz cada um de volta de onde parou."
nobody_stopped "cancelar desligou alguém"

step="desligar tudo com um a trabalhar"
"$claude" --resume "$first" -- "[kb:ocupado]" >/dev/null
press click "Desligar tudo"
press says "traz cada um de volta de onde parou."
press click "Desligar tudo"
press says "Estacionando os agentes do Mac"
sleep 175
press says "O Mac ainda não desligou"
press says "Nenhum agente do Mac foi parado."
nobody_stopped "com um a trabalhar, a Bridge parou alguém ou gravou o diário"

step="esperar mais, e ele acaba"
press click "Esperar mais"
press says "Estacionando os agentes do Mac"
nobody_stopped "esperar mais parou alguém"
"$claude" --resume "$first" -- "[kb:diz acabei]" >/dev/null
press says "2 agentes estacionados no Mac."
[ "$(awake)" = 0 ] || fail "ainda há $(awake) ligados"
[ -f "$parked" ] || fail "faltou gravar quem foi desligado"

step="fechar a Bridge, abrir e retomar"
quit
start bridge
press says "2 agentes estacionados no Mac"
press click "Retomar"
press says "2 agentes voltaram no Mac."
[ "$(awake)" = 2 ] || fail "deviam voltar dois, e voltaram $(awake)"
[ "$(field sessionId | sort)" = "$both" ] || fail "não voltaram as mesmas conversas"
[ ! -e "$parked" ] || fail "o diário ficou depois de todos voltarem"
for said in "sou o primeiro" "sou o segundo"; do
  [ "$(grep -rh '"type":"user"' "$HOME/.claude/projects" | grep -c "$said")" = 1 ] || fail "'$said' devia estar uma vez nas conversas"
done

step="desligar agora, com um a trabalhar"
"$claude" --resume "$first" -- "[kb:ocupado]" >/dev/null
press click "Desligar tudo"
press click "Desligar agora, sem esperar"
press says "2 agentes estacionados no Mac."
[ "$(awake)" = 0 ] || fail "ainda há $(awake) ligados"

step="retomar, para poder apagar os dados"
press click "Retomar"
press says "2 agentes voltaram no Mac."
[ "$(awake)" = 2 ] && [ ! -e "$parked" ] || fail "deviam voltar os dois antes de apagar"

step="apagar os dados, e cancelar"
data="$HOME/Library/Application Support"
[ -f "$HOME/Library/Logs/Bridge/bridge.log" ] || fail "devia haver um log para apagar"
press click "Ajustes"
press click "Apagar…"
press says "O que sai"
press click "Cancelar"
press gone "O que sai"
[ -f "$data/KiwiBridge/presets.json" ] || fail "cancelar apagou os presets"

step="apagar os dados"
press click "Apagar…"
press says "O que sai"
press click "Apagar"
press says "Os dados da Bridge foram apagados deste computador."
press click "OK"
for _ in {1..100}; do kill -0 "$pid" 2>/dev/null || { pid=; break; }; sleep 0.1; done
[ -z "$pid" ] || fail "o app não fechou depois de apagar"
sleep 2
left=$(find "$data" -maxdepth 1 -name 'KiwiBridge*')
[ -z "$left" ] || fail "ficou: $left"
[ ! -e "$HOME/Library/Logs/Bridge" ] || fail "o log voltou: $(cat "$HOME/Library/Logs/Bridge/"*)"
left=$(settings_left "$bundle")
[ -z "$left" ] || fail "ajustes do app que ficaram: $left"
[ -f "$talk" ] || fail "apagar os dados da Bridge levou a conversa"
[ "$(awake)" = 2 ] || fail "apagar os dados da Bridge mexeu nos agentes: $(agents)"
for id in $(field id); do "$claude" rm "$id" >/dev/null; done
[ "$(count)" = 0 ] || fail "a prova deixou agentes: $(agents)"

step="na demonstração, ir a outro computador pela roda, e voltar pelo do meio"
open -n --env BRIDGE_LANGUAGE=pt "$app" --args --demo --section bridge --demo-computer hubFive
for _ in {1..50}; do
  pid=$(pgrep -n -f "Contents/MacOS/KiwiBridge --demo --section bridge" || true)
  [ -z "$pid" ] || break
  sleep 0.1
done
[ -n "$pid" ] || fail "a demonstração não abriu"
athome="Trazer 3 pra cá"
press says "$athome"
press click "Servidor*"
press gone "$athome"
screencapture -x "$shots/bridge-mac-wheel-away.png" || true
press click "Mac, você está aqui*"
press says "$athome"
screencapture -x "$shots/bridge-mac-wheel-back.png" || true
quit

echo "buttons-mac: na app que vai para as pessoas, os botões de agentes, presets, Ajustes, Desligar tudo e Retomar fazem o que dizem, cancelar não muda nada, e apagar os dados não deixa nenhum."
whole=yes
