#!/usr/bin/env bash
set -euo pipefail
whole=
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "opens-mac: abre o app e põe um claude imitado na pasta da pessoa, só corre no CI." >&2; exit 2; }
cd "$(dirname "$0")/.."
app="$PWD/build/app.noindex/Bridge.app"
fake="$PWD/tauri/target/debug/fake-claude"
claude="$HOME/.local/bin/claude"
pid=
fail() {
  echo "opens-mac: $1" >&2
  mkdir -p build/prints
  screencapture -x build/prints/failed-opens.png || true
  tail -n 30 "$HOME/Library/Logs/Bridge/bridge.log" >&2 || true
  exit 1
}
[ -x "$app/Contents/MacOS/KiwiBridge" ] || fail "falta o app. Monte antes: scripts/build-app.sh release"
[ -x "$fake" ] || fail "falta o claude imitado: cargo build -p bridge-prova"
[ ! -e "$claude" ] || fail "já há um claude em $claude"
unset BRIDGE_LANGUAGE
bundle=com.kiwiinit.kiwibridge
log="$HOME/Library/Logs/Bridge/bridge.log"
data="$HOME/Library/Application Support/KiwiBridge"
work=$(mktemp -d)
finish() {
  [ -z "$pid" ] || kill -9 "$pid" 2>/dev/null || true
  defaults delete "$bundle" >/dev/null 2>&1 || true
  rm -rf "${work:?}" "$claude"
  [ -n "$whole" ] || exit 1
}
trap finish EXIT
mkdir -p "$(dirname "$claude")"
printf '#!/bin/sh\necho "$@" >> "%s/asked"\nKB_FAKE_CLAUDE_HOME="%s" exec "%s" "$@"\n' "$work" "$work" "$fake" >"$claude"
chmod +x "$claude"
swiftc -O scripts/open-at-login.swift -o "$work/open"
windows() { "$work/open" windows "$pid"; }
has_window() { for _ in {1..40}; do [ "$(windows)" = 0 ] || return 0; sleep 0.25; done; return 1; }
has_none() { for _ in {1..40}; do [ "$(windows)" != 0 ] || return 0; sleep 0.25; done; return 1; }
quit() {
  kill "$pid"
  for _ in {1..50}; do kill -0 "$pid" 2>/dev/null || { pid=; return 0; }; sleep 0.1; done
  fail "o app não fechou em 5 s"
}

speaks() {
  for _ in {1..40}; do
    grep "a Bridge abriu (pid $pid," "$log" 2>/dev/null | grep -q "língua $1)" && return 0
    sleep 0.25
  done
  return 1
}
opened() { pid=$("$work/open" person "$app") || fail "o app não abriu"; }

case "$(defaults read -g AppleLanguages | tr -d ' \n("')" in en*) ;; *) fail "esta máquina não está em inglês: a prova da língua não valia" ;; esac
mv "$data" "$work/data" 2>/dev/null || true
defaults delete "$bundle" >/dev/null 2>&1 || true
for time in primeira segunda; do
  opened
  speaks en || fail "nova, num Mac em inglês, a Bridge não abriu em inglês na $time vez"
  quit
done
defaults delete "$bundle" language
defaults write "$bundle" aceitaAvisos -bool true
opened
speaks pt || fail "com dados de antes, a Bridge não ficou em português"
quit
echo "  ok  a língua: nova segue o Mac, com dados de antes fica em português"

pid=$("$work/open" login "$app") || fail "o app não abriu como no arranque do Mac"
for _ in {1..32}; do
  kill -0 "$pid" 2>/dev/null || fail "aberto pelo arranque do Mac, o app fechou sozinho"
  [ "$(windows)" = 0 ] || fail "aberto pelo arranque do Mac, mostrou uma janela"
  sleep 0.25
done
grep -q agents "$work/asked" 2>/dev/null || fail "sem janela, a Bridge não leu os agentes: nada arrancou"
open "$app"
has_window || fail "já aberta na barra, a Bridge não mostrou a janela quando a pessoa a abriu"
quit
pid=$("$work/open" person "$app") || fail "o app não abriu"
has_window || fail "aberto pela pessoa, o app não mostrou a janela"
"$work/open" close "$pid" || fail "não deu para fechar a janela"
has_none || fail "fechada, a janela continuou à vista"
kill -0 "$pid" 2>/dev/null || fail "fechada a janela, o app saiu"
open "$app"
has_window || fail "fechada a janela, abrir a Bridge outra vez não a trouxe de volta"
quit
echo "opens-mac: pelo arranque do Mac a Bridge fica só na barra e já trabalha; pela pessoa, mostra a janela, também com ela já aberta na barra ou depois de fechada. Nova, fala a língua do Mac; com dados de antes, português."
whole=yes
