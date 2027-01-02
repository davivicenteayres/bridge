#!/usr/bin/env bash
set -euo pipefail
whole=
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "home-buttons-mac: liga um sshd e carrega em botões, só corre no CI." >&2; exit 2; }
cd "$(dirname "$0")/.."
half=${3:-}
case "$#-$half" in 3-clicks | 3-waits | 3-accepted) ;; *) echo "uso: scripts/home-buttons-mac.sh KB_PROVA CLAUDE_IMITADO clicks|waits" >&2; exit 2 ;; esac
prova=$(cd "$(dirname "$1")" && pwd -P)/$(basename "$1")
fake=$(cd "$(dirname "$2")" && pwd -P)/$(basename "$2")
app="${KB_SWAPPED_APP:-$PWD/build/app.noindex/Bridge.app}"
shots="$PWD/build/prints"
data="$HOME/Library/Application Support/KiwiBridge"
claude="$HOME/.local/bin/claude"
here="$HOME/kb-code"
port=22022
step="preparar"
pid=
ready=
work=$(cd "$(mktemp -d)" && pwd -P)
there="$work/windows-home"
asked="$work/asked.log"
finish() {
  code=$?
  if [ "$code" != 0 ] || [ -z "$whole" ]; then
    screencapture -x "$shots/failed-home-buttons.png" || true
    echo "--- o que a Bridge pediu ao Windows" >&2
    tail -n 30 "$asked" >&2 2>/dev/null || true
    echo "--- o sshd" >&2
    tail -n 15 "$work/sshd.log" >&2 2>/dev/null || true
    echo "--- a Bridge" >&2
    tail -n 40 "$HOME/Library/Logs/Bridge/bridge.log" >&2 2>/dev/null || true
  fi
  [ -z "$pid" ] || kill -9 "$pid" 2>/dev/null || true
  [ ! -s "$work/sshd.pid" ] || kill "$(cat "$work/sshd.pid")" 2>/dev/null || true
  if [ -n "$ready" ]; then
    rm -rf "${data:?}" "${here:?}" "${claude:?}" "$HOME/.claude" "$HOME/.ssh/config"
    [ ! -e "$work/ssh-config" ] || mv "$work/ssh-config" "$HOME/.ssh/config"
    defaults delete "$bundle" >/dev/null 2>&1 || true
  fi
  rm -rf "${work:?}"
  [ -n "$whole" ] || exit 1
}
trap finish EXIT
fail() {
  echo "home-buttons-mac: em '$step', $1" >&2
  exit 1
}
press() {
  "$work/press" "$pid" "$@" && return 0
  kill -0 "$pid" 2>/dev/null || fail "o app fechou sozinho antes de: $*"
  fail "não foi possível: $*"
}
picture() { screencapture -x "$shots/bridge-mac-home-$1.png" || true; }
until_true() { for _ in {1..120}; do "$@" && return 0; sleep 0.5; done; return 1; }
on_mac() { "$claude" "$@"; }
on_windows() { "$work/claude-windows" "$@"; }
about() {
  "$1" agents --json --all | python3 -c '
import json, sys
for one in json.load(sys.stdin):
    if one["sessionId"] == sys.argv[1]:
        print("vivo" if one.get("pid") else "parado", one["cwd"], one.get("status"))' "$2"
}
lives_on() { [[ "$(about "$1" "$2")" == vivo* ]]; }
gone_from() { [[ "$(about "$1" "$2")" != vivo* ]]; }
newest() { "$1" agents --json --all | python3 -c 'import json, sys; print(max(json.load(sys.stdin), key=lambda one: one["startedAt"])["name"])'; }
session_of() { "$1" agents --json --all | python3 -c 'import json, sys; print("".join(one["sessionId"] for one in json.load(sys.stdin) if one["name"] == sys.argv[1]))' "$2"; }
where_is() { "$1" agents --json --all | python3 -c 'import json, sys; print("".join(one["cwd"] for one in json.load(sys.stdin) if one["name"] == sys.argv[1]))' "$2"; }
talks_in() { find "$1/.claude/projects" -name "$2.jsonl" 2>/dev/null; }
git_in() { git -C "$1" -c user.name=kb-prova -c user.email=kb-prova@example.invalid "${@:2}"; }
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
everything_known() { ! grep DESCONHECIDO "$asked" >&2 || fail "a Bridge pediu ao Windows o que a prova não conhece: ensina-o em Tests/Prova/Door.swift"; }

[ -x "$app/Contents/MacOS/KiwiBridge" ] || fail "falta o app"
for used in "$data" "$claude" "$HOME/.claude" "$here"; do [ ! -e "$used" ] || fail "já há $used"; done
bundle=$(defaults read "$app/Contents/Info" CFBundleIdentifier)
ready=1
mkdir -p "$shots" "$(dirname "$claude")" "$HOME/.ssh" "$data" "$here" "$there/code" "$work/keys"
chmod +x "$prova" "$fake"
swiftc -O scripts/press.swift -o "$work/press"
printf '#!/bin/sh\nKB_FAKE_CLAUDE_HOME="$HOME" exec "%s" "$@"\n' "$fake" >"$claude"
printf '#!/bin/sh\nKB_FAKE_CLAUDE_SHOWN_HOME='"'"'C:\\Users\\dev'"'"' KB_FAKE_CLAUDE_HOME="%s" exec "%s" "$@"\n' "$there" "$fake" >"$work/claude-windows"
printf '#!/bin/sh\nexec "%s" --windows-door "%s" "%s" "%s"\n' "$prova" "$there" "$work/claude-windows" "$asked" >"$work/windows"
chmod +x "$claude" "$work/claude-windows" "$work/windows"

step="um sshd só desta máquina"
for key in host person; do ssh-keygen -q -t ed25519 -N "" -C kb-prova -f "$work/keys/$key"; done
cat >"$work/sshd.conf" <<C
Port $port
ListenAddress 127.0.0.1
HostKey $work/keys/host
AuthorizedKeysFile $work/keys/person.pub
PidFile $work/sshd.pid
StrictModes no
UsePAM no
PasswordAuthentication no
KbdInteractiveAuthentication no
MaxStartups 100
MaxSessions 100
Subsystem sftp /usr/libexec/sftp-server
ForceCommand $work/windows
C
/usr/sbin/sshd -f "$work/sshd.conf" -E "$work/sshd.log" || fail "o sshd não abriu: $(cat "$work/sshd.log")"
[ ! -e "$HOME/.ssh/config" ] || mv "$HOME/.ssh/config" "$work/ssh-config"
cat >"$HOME/.ssh/config" <<C
Host windows
  HostName 127.0.0.1
  Port $port
  User $(id -un)
  IdentityFile $work/keys/person
  IdentitiesOnly yes
  UserKnownHostsFile $work/keys/known
  StrictHostKeyChecking accept-new
C
chmod 600 "$HOME/.ssh/config"
ssh -o BatchMode=yes windows exit || fail "o Windows imitado não respondeu: $(cat "$work/sshd.log")"
! ssh -o BatchMode=yes windows whoami 2>/dev/null || fail "o Windows imitado aceitou um comando que não conhece"
grep -q DESCONHECIDO "$asked" || fail "um comando desconhecido não ficou escrito"
: >"$asked"

step="um projeto nos dois lados, e um agente no Windows"
git init -q --bare -b main "$work/github.git"
git clone -q "$work/github.git" "$here/side-project" 2>/dev/null
echo um >"$here/side-project/um.txt"
git_in "$here/side-project" add -A
git_in "$here/side-project" commit -qm "um"
git_in "$here/side-project" push -q origin HEAD:main
git clone -q "$work/github.git" "$there/code/side-project"
for folder in "$here/side-project" "$there/code/side-project"; do
  git -C "$folder" config user.name kb-prova
  git -C "$folder" config user.email kb-prova@example.invalid
done
(cd "$there/code/side-project" && printf '\n\n' | on_windows --settings '{}' >/dev/null)
(cd "$here/side-project" && printf '\n\n' | on_mac --settings '{}' >/dev/null)
(cd "$there/code/side-project" && on_windows --bg --name b-1 "a minha conversa [kb:diz feito]" >/dev/null)
agent=$(session_of on_windows b-1)
echo dois >"$there/code/side-project/dois.txt"
git_in "$there/code/side-project" add -A
git_in "$there/code/side-project" commit -qm "dois, por enviar"
head=$(git -C "$there/code/side-project" rev-parse HEAD)
printf '{"side-project": "%s"}' "$here/side-project" >"$data/project-folders.json"
defaults write "$bundle" aceitaAvisos -bool true
defaults write "$bundle" ponteAoVivo -bool true

step="a Bridge vê o Windows"
start bridge
press says "Trazer o b-1 pra cá"
picture 1-windows

clicks() {
  step="liberar o Windows, e cancelar"
  press menu "Só liberar o Windows" "Estacionar quem está lá e liberar"
  press says "Liberar o Windows?"
  press click "Cancelar"
  press gone "Liberar o Windows?"
  lives_on on_windows "$agent" || fail "cancelar parou o agente"

  step="liberar o Windows"
  press menu "Só liberar o Windows" "Estacionar quem está lá e liberar"
  press click "Liberar o Windows"
  press says "Religar o Windows"
  until_true gone_from on_windows "$agent" || fail "o Windows está livre, e o agente continua ligado"
  picture 2-free

  step="religar o Windows"
  press click "Religar o Windows"
  press says "Trazer o b-1 pra cá"
  until_true lives_on on_windows "$agent" || fail "religado, o agente não voltou"
  everything_known

  step="nunca sai daqui"
  press click "Ajustes"
  press click "Marcar pasta…"
  press folder "Marcar" "$here/side-project"
  press says "marcado "
  picture 3-marked
  press click "Ponte"
  press says "nunca sai daqui"
  press gone "Trazer o b-1 pra cá"
  picture 4-stays
  press click "Ajustes"
  press click "Tirar a marca de *"
  press click "Tirar a marca"
  press says "Nenhuma pasta marcada."
  press click "Ponte"

  step="trazer, e cancelar a confirmação"
  press click "Trazer o b-1 pra cá"
  press says "Confirme com o Touch ID"
  sleep 3
  picture 5-asks
  "$work/press" "$pid" escape
  press says "Cancelado. Ninguém saiu do Windows."
  lives_on on_windows "$agent" || fail "cancelar a confirmação parou o agente"
  [ -z "$(about on_mac "$agent")" ] || fail "o agente veio sem a confirmação da pessoa"
  echo "home-buttons-mac: a confirmação aceite não se prova aqui: a senha desta máquina não é conhecida." >&2

  step="trazer pelo motor da Bridge"
  "$prova" --bring b-1 || fail "o agente não veio"
  until_true lives_on on_mac "$agent" || fail "o agente não vive no Mac"
  gone_from on_windows "$agent" || fail "o agente vive nos dois lados"
  grep -q "a minha conversa" "$(talks_in "$HOME" "$agent")" || fail "a conversa não veio"
  git -C "$here/side-project" cat-file -e "$head" || fail "o commit por enviar não veio"

  step="devolver"
  press click "Atualizar"
  press click "Mandar o b-1 pro Windows"
  press says "1 agente chegou no Windows."
  picture 6-back
  until_true lives_on on_windows "$agent" || fail "o agente não voltou ao Windows"
  gone_from on_mac "$agent" || fail "o agente ficou nos dois lados"
  press click "Ok"
  everything_known

  step="um agente novo no Windows, sem escolher a pasta"
  mkdir "$there/Bridge"
  (cd "$there/Bridge" && printf '\n\n' | on_windows --settings '{}' >/dev/null)
  rmdir "$there/Bridge"
  press click "Agentes"
  press click "Novo agente no Windows"
  press type "Mensagem inicial, opcional" "sem escolher a pasta"
  press click "Abrir"
  press gone "Abre em segundo plano, sem janela."
  opened=$(newest on_windows)
  [ "$(where_is on_windows "$opened")" = 'C:\Users\dev\Bridge' ] || fail "devia ter aberto na pasta padrão do Windows, e abriu em $(where_is on_windows "$opened")"
  picture 8-default-there
  press click "Parar o agente $opened"
  press click "Parar"
  press gone "Parar o agente $opened"

  step="trocar a pasta padrão deste Mac"
  mkdir "$here/outra"
  press click "Ajustes"
  press click "Trocar…" "Pasta padrão dos agentes"
  press folder "Usar" "$here/outra"
  press says "Usar ~/kb-code/outra como pasta padrão?"
  press click "Confiar e usar"
  press says "Voltar pra ~/Bridge"
  picture 9-default-here
  press click "Agentes"
  press click "Novo agente no Mac"
  press type "Mensagem inicial, opcional" "na pasta nova"
  press click "Abrir"
  press gone "Abre em segundo plano, sem janela."
  opened=$(newest on_mac)
  [ "$(where_is on_mac "$opened")" = "$here/outra" ] || fail "devia ter aberto em $here/outra, e abriu em $(where_is on_mac "$opened")"
  press click "Parar o agente $opened" "Mac"
  press click "Parar"
  until_true gone_from on_mac "$(session_of on_mac "$opened")" || fail "o agente novo não parou"

  step="parar e tirar da lista, num worktree do Claude"
  (cd "$here/side-project" && on_mac --bg --name arvore --worktree prova "na árvore [kb:diz feito]" >/dev/null)
  tree=$(where_is on_mac arvore)
  [ "$tree" != "$here/side-project" ] && [ -d "$tree" ] || fail "o agente devia trabalhar num worktree, e está em $tree"
  echo "por guardar" >"$tree/solto.txt"
  press click "Parar o agente arvore"
  press click "Parar"
  press says "ele trabalha num worktree do Claude"
  [ -f "$tree/solto.txt" ] || fail "Parar apagou o que estava no worktree"
  press click "Tirar da lista o agente arvore"
  press click "Tirar da lista"
  press says "ele trabalha num worktree do Claude"
  picture 10-worktree
  [ -f "$tree/solto.txt" ] || fail "Tirar da lista apagou o que estava no worktree"
  [ "$(where_is on_mac arvore)" = "$tree" ] || fail "o agente do worktree saiu da lista"

}

waits() {
  step="liberar com um a trabalhar, e deixar ligado"
  on_windows --resume "$agent" -- "[kb:ocupado]" >/dev/null
  press click "Ponte"
  press menu "Só liberar o Windows" "Estacionar quem está lá e liberar"
  press click "Liberar o Windows"
  sleep 175
  press says "O Windows ainda não está livre"
  picture 11-still-working
  lives_on on_windows "$agent" || fail "a Bridge parou quem trabalhava, sem perguntar"
  press click "Deixar ligado"
  press gone "O Windows ainda não está livre"
  lives_on on_windows "$agent" || fail "Deixar ligado parou o agente"

  step="liberar com um a trabalhar, e parar mesmo assim"
  press menu "Só liberar o Windows" "Estacionar quem está lá e liberar"
  press click "Liberar o Windows"
  sleep 175
  press says "O Windows ainda não está livre"
  press click "Parar mesmo assim"
  press says "Religar o Windows"
  until_true gone_from on_windows "$agent" || fail "Parar mesmo assim não parou o agente"
  press click "Religar o Windows"
  until_true lives_on on_windows "$agent" || fail "o agente parado a meio não voltou"
}

accepted() {
  step="trazer até ao fim, com a confirmação aceite pelo app estragado"
  press click "Trazer o b-1 pra cá"
  press says "1 agente chegou no Mac."
  picture 12-brought
  until_true lives_on on_mac "$agent" || fail "o agente não vive no Mac"
  gone_from on_windows "$agent" || fail "o agente vive nos dois lados"
  grep -q "a minha conversa" "$(talks_in "$HOME" "$agent")" || fail "a conversa não veio"
  git -C "$here/side-project" cat-file -e "$head" || fail "o commit por enviar não veio"
}

"$half"
everything_known
[ "$half" = clicks ] && does="liberar, religar, marcar, devolver, abrir na pasta padrão, parar e tirar da lista fazem o que dizem, e trazer não traz sem a confirmação" ||
  does="com um agente a trabalhar, Deixar ligado não o para, e Parar mesmo assim para-o e Religar trá-lo de volta"
if [ "$half" = accepted ]; then
  echo "home-buttons-mac: num app ESTRAGADO, que diz sozinho que a pessoa aceitou, sem abrir a caixa do macOS, o botão Trazer traz o agente, a conversa e o commit. Nenhuma pessoa aceitou nada, e o dedo fica por provar."
  whole=yes
  exit 0
fi
echo "home-buttons-mac: no app que se entrega, com um Windows imitado ao fim do ssh, $does."
whole=yes
