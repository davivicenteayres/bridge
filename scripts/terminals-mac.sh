#!/usr/bin/env bash
set -euo pipefail
whole=
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "terminals-mac: abre terminais, carrega em botões e escreve no teclado, só corre no CI." >&2; exit 2; }
cd "$(dirname "$0")/.."
app="$PWD/build/app.noindex/Bridge.app"
fake=${2:-$PWD/tauri/target/debug/fake-claude}
claude="$HOME/.local/bin/claude"
shots="$PWD/build/prints"
which=${1:-}
case "$which" in terminal | iterm2 | ghostty | rex) ;; *) echo "uso: scripts/terminals-mac.sh terminal|iterm2|ghostty|rex [CLAUDE_IMITADO]" >&2; exit 2 ;; esac
step="preparar"
pid=
owner=
fail() {
  echo "terminals-mac: em '$step', $1" >&2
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
    screencapture -x "$shots/failed-terminal-$which.png" || true
    tail -n 30 "$HOME/Library/Logs/Bridge/bridge.log" >&2 || true
  fi
  [ -z "$pid" ] || kill -9 "$pid" 2>/dev/null || true
  [ -z "$owner" ] || pkill -f "$owner" 2>/dev/null || true
  for id in $(field id); do "$claude" rm "$id" >/dev/null || true; done
  rm -rf "${work:?}" "$claude"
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
front() { lsappinfo info -only bundleid "$(lsappinfo front)" | cut -d'"' -f4; }
in_front() { [ "$(front)" = "$1" ]; }
stays_in_front() {
  local kept=0
  for _ in {1..60}; do
    if in_front "$bridge"; then kept=$((kept + 1)); else
      kept=0
      open "$app"
      sleep 1
    fi
    [ "$kept" -lt 10 ] || return 0
    sleep 0.2
  done
  return 1
}
one_session() { [ "$(count)" = 1 ]; }
nobody() { [ "$(count)" = 0 ]; }

printf '#!/bin/sh\nexec "%s"\n' "$claude" >"$work/sessao.command"
printf '#!/bin/sh\ntouch "%s/outra"\nexec cat >>"%s/outra"\n' "$work" "$work" >"$work/outra.command"
chmod +x "$work"/*.command
heard() { grep -rqs "$1" "$work/casa/.claude/projects"; }
other_heard() { grep -qs "$1" "$work/outra"; }

got() {
  curl -fsSL --max-time 300 -o "$work/$1" "$2"
  echo "$3  $work/$1" | shasum -a 256 -c - >/dev/null || fail "a descarga do $name não é a esperada"
}
from_dmg() {
  hdiutil attach -quiet -nobrowse -readonly -mountpoint "$work/disco" "$work/$1"
  ditto "$work/disco/$2" "/Applications/$2"
  hdiutil detach -quiet "$work/disco"
}
genuine() { codesign --verify --deep --strict "$1" || fail "o $name instalado não está inteiro"; }
says_yes_slowly() {
  step="$name: a pergunta do macOS, com uma pessoa que demora"
  until_true in_front com.apple.UserNotificationCenter || fail "o macOS devia perguntar se a Bridge pode controlar o $name"
  sleep 8
  asks=$(pgrep -n UserNotificationCenter)
  "$work/press" "$asks" click "Allow" "wants access to control" || fail "não foi possível aceitar"
  if [ "$which" = iterm2 ] && "$work/press" "$asks" says "find devices on local networks" 2>/dev/null; then
    step="$name: a pergunta dele sobre a rede"
    "$work/press" "$asks" click "Don’t Allow" "find devices on local networks" || fail "não foi possível recusar"
  fi
}
asks_first=no
second_tab=yes

step="abrir a Bridge"
bridge=$(defaults read "$app/Contents/Info" CFBundleIdentifier)
rm -rf "$HOME/Library/Application Support/KiwiBridge"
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
press says "Novo agente no Mac"

case "$which" in
terminal)
  name=Terminal bundle=com.apple.Terminal owner="Terminal.app/Contents/MacOS/Terminal" asks_first=yes
  defaults write -g AppleWindowTabbingMode always
  opens_session() { open -a Terminal "$work/sessao.command"; }
  opens_other() { open -a Terminal "$work/outra.command"; }
  ;;
iterm2)
  name=iTerm2 bundle=com.googlecode.iterm2 owner="iTerm.app/Contents/MacOS/iTerm2" asks_first=yes
  got iterm.zip https://iterm2.com/downloads/stable/iTerm2-3_7_11.zip 78cb4c07841388b04b4d632554c7bed4e6d94f1b1864fc85e1e21ec6e39cee58
  ditto -x -k "$work/iterm.zip" /Applications
  genuine /Applications/iTerm.app
  defaults write "$bundle" SUEnableAutomaticChecks -bool false
  defaults write "$bundle" PromptOnQuit -bool false
  runs() {
    open -a /Applications/iTerm.app "$1"
    until_true pgrep -n -x iTerm2 >/dev/null || fail "o iTerm2 não abriu"
    "$work/press" "$(pgrep -n -x iTerm2)" click "OK" || fail "o iTerm2 devia perguntar se pode correr o arquivo"
  }
  opens_session() { runs "$work/sessao.command"; }
  opens_other() { runs "$work/outra.command"; }
  ;;
ghostty)
  name=Ghostty bundle=com.mitchellh.ghostty owner="Ghostty.app/Contents/MacOS/ghostty" second_tab=no
  got ghostty.dmg https://release.files.ghostty.org/1.4.0/Ghostty.dmg 3a02075dbd24318d778426af41dee5507d53ecc4578ede96912ec9ce6d18d3e8
  from_dmg ghostty.dmg Ghostty.app
  genuine /Applications/Ghostty.app
  opens_session() { open -na /Applications/Ghostty.app --args -e "$work/sessao.command"; }
  ;;
rex)
  name=Rex bundle=com.superlogical.rex owner="Rex.app/Contents/MacOS/"
  got rex.dmg https://blob.superlogical.com/public/rex-app/stable-arm64/Rex-1.0.2-2522.dmg cf0828390391bf631e5b3624ac1f8e7a3936a741164aa8d5bada913a9cec36d4
  from_dmg rex.dmg Rex.app
  genuine /Applications/Rex.app
  defaults write "$bundle" Onboarding.firstRun done
  defaults write "$bundle" rex.client.remoteControl -bool true
  open /Applications/Rex.app
  sleep 10
  screencapture -x "$shots/terminal-Rex-aberto.png"
  rex=$(find "$HOME/Library/Application Support/com.superlogical.rex" -path '*Rex Server.app/Contents/MacOS/rex' 2>/dev/null | head -n 1)
  [ -x "$rex" ] || fail "o Rex abriu sem instalar o servidor dele"
  opens_session() {
    shown=$("$rex" new prova --shell=none -- "$work/sessao.command")
    "$rex" do session.select "session_id=$shown"
  }
  opens_other() {
    "$rex" run -s "$shown" --shell=none -- "$work/outra.command"
    open /Applications/Rex.app
    "$rex" do client.tab.goto index=-1
  }
  ;;
esac

step="$name: abrir a sessão"
opens_session
until_true one_session || fail "a sessão não abriu"
if [ "$second_tab" = yes ]; then
  step="$name: outra aba à frente"
  opens_other
  until_true test -e "$work/outra" || fail "a outra aba não abriu"
  until_true in_front "$bundle" || fail "devia estar à frente, e está $(front)"
  sleep 2
  screencapture -x "$shots/terminal-$name-antes.png"
  "$work/press" "$pid" write "antes do clique $which"
  until_true other_heard "antes do clique $which" || fail "a outra aba devia estar à frente antes do clique"
  ! heard "antes do clique $which" || fail "a aba da sessão já estava à frente: não prova nada"
fi

step="$name: aberto e à frente"
until_true in_front "$bundle" || fail "devia estar à frente, e está $(front)"
step="$name: Ir pro terminal"
stays_in_front || fail "a Bridge devia ficar 2 s à frente, e está $(front)"
press click "Ir pro terminal"
[ "$asks_first" = no ] || says_yes_slowly
step="$name: o que ficou à frente"
until_true in_front "$bundle" || fail "devia ter vindo para a frente, e está $(front)"
sleep 2
screencapture -x "$shots/terminal-$name-depois.png"
"$work/press" "$pid" write "depois do clique $which"
until_true heard "depois do clique $which" || fail "a aba da sessão não ficou à frente"
! other_heard "depois do clique $which" || fail "ficou à frente a outra aba"
if [ "$second_tab" = no ]; then
  press says "Trouxe o $name pra frente. Nele eu não sei escolher a aba."
  echo "terminals-mac: $name: o clique traz o app para a frente, e a Bridge diz que não escolhe a aba."
else
  press gone "Trouxe o $name"
  echo "terminals-mac: $name: com duas abas, o clique leva à da sessão."
fi

step="$name: a sessão fecha"
for id in $(field id); do "$claude" rm "$id" >/dev/null; done
press gone "Ir pro terminal"
whole=yes
