#!/usr/bin/env bash
set -euo pipefail
whole=
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "presets-mac: põe um claude imitado na pasta da pessoa e carrega em botões, só corre no CI." >&2; exit 2; }
cd "$(dirname "$0")/.."
app="$PWD/build/app.noindex/Bridge.app"
fake=${1:-$PWD/tauri/target/debug/fake-claude}
claude="$HOME/.local/bin/claude"
shots="$PWD/build/prints"
data="$HOME/Library/Application Support/KiwiBridge"
step="preparar"
pid=
bridge=
fail() {
  echo "presets-mac: em '$step', $1" >&2
  exit 1
}
[ -x "$app/Contents/MacOS/KiwiBridge" ] || fail "falta o app. Monte antes: scripts/build-app.sh release"
[ -f "$fake" ] || fail "falta o claude imitado: cargo build -p bridge-prova"
[ ! -e "$claude" ] || fail "já há um claude em $claude"
work=$(mktemp -d)
mkdir -p "$shots" "$(dirname "$claude")"
cp "$fake" "$work/fake-claude"
chmod +x "$work/fake-claude"
finish() {
  code=$?
  if [ "$code" != 0 ] || [ -z "$whole" ]; then
    screencapture -x "$shots/failed-presets.png" || true
    tail -n 30 "$HOME/Library/Logs/Bridge/bridge.log" >&2 || true
  fi
  [ -z "$pid" ] || kill -9 "$pid" 2>/dev/null || true
  for id in $(field id); do "$claude" rm "$id" >/dev/null || true; done
  rm -rf "${work:?}" "$claude"
  if [ -n "$bridge" ]; then
    rm -rf "${data:?}"
    defaults delete "$bridge" >/dev/null 2>&1 || true
  fi
  [ -n "$whole" ] || exit 1
}
trap finish EXIT
printf '#!/bin/sh\nKB_FAKE_CLAUDE_HOME="%s" exec "%s" "$@"\n' "$work/casa" "$work/fake-claude" >"$claude"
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
until_true() { for _ in {1..100}; do "$@" && return 0; sleep 0.2; done; return 1; }

flags() {
  python3 - "$work/casa" "$1" "$2" <<'P'
import json, pathlib, sys
home, name, want = sys.argv[1], sys.argv[2], json.loads(sys.argv[3])
there = [json.loads(p.read_text()) for p in pathlib.Path(home, ".claude/jobs").glob("*/fake.json")]
mine = [a for a in there if a["id"] == name]
if len(mine) != 1:
    sys.exit(f"devia haver um agente {name}, e há {len(mine)}")
flags = mine[0]["flags"]
def value(flag):
    return flags[flags.index(flag) + 1] if flag in flags else None
settings = json.loads(value("--settings"))
got = {
    "modelo": value("--model"), "esforço": value("--effort"), "janela": settings["autoCompactWindow"],
    "janela do modelo": settings["modelSettings"][value("--model")]["autoCompactWindow"],
    "poucas ferramentas": "--tools" in flags, "lê de fora": "hooks" in settings,
    "sem confirmar": "--dangerously-skip-permissions" in flags, "instruções": value("--append-system-prompt"),
}
if got != want:
    sys.exit("o agente nasceu com " + ", ".join(f"{k} {got[k]} em vez de {want[k]}" for k in want if got[k] != want[k]))
P
}
opens_with() {
  before=$(field id | sort)
  press click "Agentes"
  press click "Novo agente no Mac"
  [ "$1" = Builder ] || press pick "Builder  ⚡" "$1"
  press click "Abrir"
  press gone "Abre em segundo plano, sem janela."
  new=$(comm -13 <(echo "$before") <(field id | sort))
  [ "$(grep -c . <<<"$new")" = 1 ] || fail "devia haver um agente novo, e há: $new"
  flags "$new" "$2" || fail "aberto com o preset $1, não é o que se escolheu"
}

step="abrir a Bridge"
bridge=$(defaults read "$app/Contents/Info" CFBundleIdentifier)
rm -rf "${data:?}"
defaults delete "$bridge" >/dev/null 2>&1 || true
open -n --env BRIDGE_LANGUAGE=pt "$app" --args --section agents
for _ in {1..50}; do
  pid=$(pgrep -n -f "Contents/MacOS/KiwiBridge --section agents" || true)
  [ -z "$pid" ] || break
  sleep 0.1
done
[ -n "$pid" ] || fail "o app não abriu"
press click "Sim, pode aceitar sozinha"
press gone "pode aceitar sozinha"

step="criar um preset"
press click "Presets"
press click "Novo preset"
press keeps "Nome" "Novo preset"
press type "Nome" "Ensaio"
press click "Haiku 5.5"
press click "baixo"
press slide "350 mil"
press click "Completo"
press turn "Pode consultar arquivos fora da pasta" on
press type "Instruções extras" "Responda em verso."
screencapture -x "$shots/presets-criado.png"
press click "Salvar"
press gone "não salvo"

step="editar um preset de origem"
press click "Explorer, *"
press keeps "Nome" "Explorer"
press click "Sonnet 5.6"
press click "máximo"
press slide "750 mil"
press click "Completo"
press turn "Agir sem pedir confirmação" off
press turn "Pode consultar arquivos fora da pasta" on
press type "Instruções extras" "Só perguntas."
screencapture -x "$shots/presets-editado.png"
press click "Salvar"
press gone "não salvo"

step="abrir com o preset criado"
opens_with "Ensaio" '{"modelo": "claude-haiku-5-5", "esforço": "low", "janela": 350000, "janela do modelo": 350000, "poucas ferramentas": false, "lê de fora": true, "sem confirmar": false, "instruções": "Responda em verso."}'

step="abrir com o preset editado"
opens_with "Explorer" '{"modelo": "claude-sonnet-5-6", "esforço": "max", "janela": 750000, "janela do modelo": 750000, "poucas ferramentas": false, "lê de fora": true, "sem confirmar": false, "instruções": "Só perguntas."}'

step="abrir com um preset em que ninguém mexeu"
opens_with "Builder" '{"modelo": "claude-opus-5-6", "esforço": "high", "janela": 400000, "janela do modelo": 400000, "poucas ferramentas": true, "lê de fora": false, "sem confirmar": true, "instruções": null}'

echo "presets-mac: pelos botões, o agente nasce com o modelo, o esforço, a janela, as ferramentas, as permissões e as instruções do preset criado e do editado."
whole=yes
