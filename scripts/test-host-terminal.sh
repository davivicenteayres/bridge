#!/usr/bin/env bash
set -euo pipefail
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "test-host-terminal: instala um serviço, só corre no CI." >&2; exit 2; }
cd "$(dirname "$0")/../tauri"
work=$(mktemp -d)
user=$(id -u)
export XDG_RUNTIME_DIR="/run/user/$user"
export BRIDGE_LANGUAGE=pt
door="$XDG_RUNTIME_DIR/bridge-host.sock"
unit=bridge-host.service
fail() {
  echo "test-host-terminal: $1" >&2
  systemctl --user status --no-pager "$unit" >&2 || true
  sudo journalctl --no-pager -n 40 "_UID=$user" >&2 || true
  exit 1
}
soon() {
  for _ in {1..60}; do
    "$@" && return 0
    sleep 0.5
  done
  return 1
}
pid() {
  systemctl --user show -P MainPID "$unit"
}
is_open() {
  [ "$(pid)" != 0 ] && ss -Hxl | grep -F "$door" >/dev/null
}
finds_agent() {
  agent=$(pgrep -f "sleep 987")
}
is_new() {
  [ "$(pid)" != 0 ] && [ "$(pid)" != "$1" ]
}
sudo loginctl enable-linger "$(id -un)"
soon test -S "$XDG_RUNTIME_DIR/bus" || fail "não há systemd deste usuário"

cargo build -p bridge-host --bin bridge-host --locked
cp target/debug/bridge-host "$work/without"
KIWIBRIDGE_ACCOUNTS=https://127.0.0.1:9 cargo build -p bridge-host --bin bridge-host --locked
host="$work/bridge-host"
cp target/debug/bridge-host "$host"
mkdir "$work/data"
KB_LIST_TO="$work/data/KiwiBridge/computers" cargo test -p bridge-host --lib --locked -- --ignored --exact keyring::tests::leaves_a_list_for_the_service
cat >"$work/service" <<P
#!/usr/bin/env bash
export XDG_DATA_HOME="$work/data"
sleep 987 &
exec "$host"
P
chmod 755 "$work/service"
KB_PROGRAM="$work/service" cargo test -p bridge-host --lib --locked -- --ignored --exact service::tests::installs_in_a_real_system || fail "não instalou"
soon is_open || fail "o serviço não abriu a porta do terminal"
[ "$(stat -c %a "$door")" = 600 ] || fail "a porta não é só do usuário"

asks() {
  code=0
  timeout 60 "$@" >"$work/said" 2>&1 </dev/null || code=$?
  cat "$work/said"
}
before=$(pid)
asks "$host" login github
[ "$code" = 1 ] || fail "login deu $code"
grep -q "servidor da Bridge não respondeu" "$work/said" || fail "o login não chegou ao serviço aberto"
asks "$host" join
[ "$code" = 1 ] || fail "join deu $code"
grep -q "servidor da Bridge não respondeu" "$work/said" || fail "o join não chegou ao serviço aberto"
[ "$(pid)" = "$before" ] || fail "um pedido do terminal parou o serviço"
asks sudo --preserve-env=XDG_RUNTIME_DIR "$host" join
[ "$code" = 3 ] || fail "com sudo deu $code"
asks env -u XDG_RUNTIME_DIR "$host" join
[ "$code" = 1 ] || fail "sem pasta de sessão deu $code"
grep -q XDG_RUNTIME_DIR "$work/said" || fail "sem pasta de sessão não diz porquê"
asks env XDG_RUNTIME_DIR=/tmp "$host" join
[ "$code" = 1 ] || fail "com a pasta de todos deu $code"
grep -q "não é só deste usuário" "$work/said" || fail "aceitou uma pasta de todos"
asks "$work/without" login
[ "$code" = 1 ] || fail "sem servidor deu $code"
asks "$work/without" install
[ "$code" = 1 ] || fail "sem servidor, install deu $code"
grep -q "sem o endereço do servidor" "$work/said" || fail "sem servidor, install não diz porquê"
[ ! -e "$HOME/.local/bin/bridge-host" ] || fail "sem servidor, install deixou lá o programa"
mkdir -p "$work/node/bin" "$work/empty"
printf '#!/bin/sh\n' >"$work/node/bin/claude"
chmod 755 "$work/node/bin/claude" "$work/node/bin"
asks env HOME="$work/empty" XDG_DATA_HOME="$work/data" PATH="$work/node/bin:/usr/bin:/bin" "$host" find-claude
[ "$code" = 0 ] || fail "find-claude deu $code"
[ "$(cat "$work/data/KiwiBridge/computers/claude")" = "$work/node/bin/claude" ] || fail "find-claude não guardou o caminho"
sudo useradd --create-home --user-group kb-private
cp "$host" /tmp/kb-find-claude
chmod 755 /tmp/kb-find-claude
finds() {
  asks sudo -u kb-private env BRIDGE_LANGUAGE=pt HOME=/home/kb-private PATH=/home/kb-private/node/bin:/usr/bin:/bin /tmp/kb-find-claude find-claude
}
sudo -u kb-private sh -c 'umask 0002; mkdir -p ~/node/bin; echo "#!/bin/sh" >~/node/bin/claude; chmod 775 ~/node/bin/claude'
finds
[ "$code" = 0 ] || fail "find-claude recusou um grupo só da pessoa"
sudo usermod --append --groups kb-private "$(id -un)"
finds
[ "$code" = 1 ] || fail "find-claude aceitou um grupo com outra pessoa"
grep -q "podem alterá-lo" "$work/said" || fail "find-claude não diz que outros o podem alterar"
rm -f /tmp/kb-find-claude
asks env HOME="$work/empty" XDG_DATA_HOME="$work/empty" PATH=/usr/bin:/bin "$host" find-claude
[ "$code" = 1 ] || fail "find-claude sem Claude deu $code"
grep -q "Não achei o Claude" "$work/said" || fail "find-claude não diz que não achou"
asks env -u BRIDGE_LANGUAGE -u LC_ALL LANG=en_US.UTF-8 HOME="$work/empty" XDG_DATA_HOME="$work/empty" PATH=/usr/bin:/bin "$host" find-claude
grep -q "Claude Code wasn't found" "$work/said" || fail "num Linux em inglês, o terminal não fala inglês"
asks "$host" forget
[ "$code" = 2 ] || fail "um comando que não existe deu $code"

systemctl --user kill -s KILL "$unit"
soon is_new "$before" || fail "o serviço não voltou depois de cair"
soon is_open || fail "a porta não voltou depois de cair"
asks "$host" login google
grep -q "servidor da Bridge não respondeu" "$work/said" || fail "depois de cair, a porta não responde"

pkill -f "sleep 987" || true
systemctl --user restart "$unit"
soon is_open || fail "o serviço não reabriu"
soon finds_agent || fail "o agente de teste não abriu"
XDG_DATA_HOME="$work/data" asks "$host" uninstall
[ "$code" = 0 ] || fail "uninstall deu $code"
kill -0 "$agent" || fail "tirar o serviço matou o agente"
kill "$agent"
[ "$(pid)" = 0 ] || fail "o serviço ficou aberto"
[ ! -e "$HOME/.config/systemd/user/$unit" ] || fail "o serviço ficou escrito"
[ -f "$work/data/KiwiBridge/computers/computers.json" ] || fail "tirar o serviço levou a lista"
asks "$host" uninstall
[ "$code" = 0 ] || fail "uninstall outra vez deu $code"

KB_PROGRAM="$work/service" cargo test -p bridge-host --lib --locked -- --ignored --exact service::tests::installs_in_a_real_system || fail "não instalou outra vez"
soon is_open || fail "o serviço não reabriu para recomeçar"
export XDG_DATA_HOME="$work/data"
list="$work/data/KiwiBridge/computers"
cp "$list/identity" "$work/before"
types() {
  code=0
  printf '%s\n' "$1" | timeout 60 "$host" start-over >"$work/said" 2>&1 || code=$?
  cat "$work/said"
}
types s
[ "$code" = 1 ] || fail "recomeçou sem um sim inteiro"
is_open || fail "sem um sim, o serviço fechou"
cmp -s "$list/identity" "$work/before" || fail "sem um sim, mudou a identidade"
crossing=$(printf 'a%.0s' {1..32})
moves="$work/data/KiwiBridge/crossings/$crossing"
mkdir -p "$moves"
chmod 700 "$moves"
cat >"$moves/state.json" <<P
{"id":"$crossing","with":"$(printf '02%.0s' {1..32})","agent":"4c86d518-b982-4015-a022-6f47f914e501","total":null,"phase":"sent","since":1000000,"stood":{"folder":"/home/dev/loja","name":"docs"}}
P
never=$(printf 'b%.0s' {1..32})
stays="$work/data/KiwiBridge/crossings/$never"
mkdir "$stays" "$work/notas"
chmod 700 "$stays"
cat >"$stays/state.json" <<P
{"id":"$never","with":"$(printf '02%.0s' {1..32})","agent":"5af853de-38d0-483b-94c0-0f58eb87dc71","total":null,"phase":"paused","since":1000000,"stood":{"folder":"$work/notas","name":"notas"}}
P
cat >"$work/node/bin/claude" <<P
#!/bin/sh
echo "\$*" >>"$work/called"
[ "\$1" != agents ] || echo '[]'
P
types sim
[ "$code" = 1 ] || fail "recomeçou com um agente a meio da mudança"
grep -q "O agente docs está mudando para: outro computador." "$work/said" || fail "start-over não diz que agente está a meio"
grep -q "na pasta /home/dev/loja: claude --resume 4c86d518" "$work/said" || fail "start-over não diz como o abrir"
grep -q "quando a Bridge abrir outra vez, com bridge-host join. Se não vai juntar de novo, abra-o aqui, na pasta $work/notas: claude --resume 5af853de" "$work/said" || fail "start-over não diz quando volta o que não saiu"
grep -q "bridge-host start-over --anyway" "$work/said" || fail "sem ninguém a responder, start-over não diz a opção"
is_open || fail "com um agente a meio, o serviço fechou"
cmp -s "$list/identity" "$work/before" || fail "com um agente a meio, mudou a identidade"
asks "$host" start-over --anyway
[ "$code" = 0 ] || fail "start-over deu $code"
grep -q "ainda aparece na conta" "$work/said" || fail "start-over não diz que o servidor não respondeu"
cmp -s "$list/identity" "$work/before" && fail "start-over deixou a mesma identidade"
grep -q '"phase":"sent"' "$moves/state.json" && [ -e "$list/let-go" ] || fail "start-over não escreveu quem falta soltar"
! grep -q 5af853de "$work/called" 2>/dev/null || fail "o que não saiu abriu antes de a Bridge abrir"
asks "$host" join
[ "$code" = 1 ] || fail "join logo depois de recomeçar deu $code"
grep -q "servidor da Bridge não respondeu" "$work/said" || fail "logo depois de recomeçar, o join não abriu"
grep -q '"phase":"back"' "$moves/state.json" && [ ! -e "$list/let-go" ] || fail "ao abrir, a Bridge não soltou o agente que estava a meio"
grep -q '"phase":"back"' "$stays/state.json" || fail "ao abrir, a Bridge não deu por voltado o que não saiu"
grep -q -- "--resume 5af853de" "$work/called" || fail "ao abrir, a Bridge não ligou o que não saiu"
! grep -q -- "--resume 4c86d518" "$work/called" || fail "a Bridge ligou o que já tinha saído"
cp "$list/identity" "$work/before"
types sim
[ "$code" = 0 ] || fail "start-over sem serviço aberto deu $code"
cmp -s "$list/identity" "$work/before" && fail "sem serviço aberto, ficou a mesma identidade"
pkill -f "sleep 987" || true
asks "$host" uninstall
[ "$code" = 0 ] || fail "uninstall no fim deu $code"
printf '{' >"$list/computers.json"
for command in status install; do
  asks "$host" "$command"
  [ "$code" = 1 ] || fail "$command com a lista estragada deu $code"
  grep -q "a lista de computadores não confere" "$work/said" || fail "$command não diz porque a Bridge não abre"
  if grep -q "bridge-host install" "$work/said"; then fail "$command manda instalar com a lista estragada"; fi
done
[ ! -e "$HOME/.config/systemd/user/$unit" ] || fail "instalou com a lista estragada"
[ "$(cat "$list/computers.json")" = '{' ] || fail "ver a lista estragada mudou-a"

unset XDG_DATA_HOME
mkdir -p "$HOME/.local/share"
ours="$HOME/.local/share/KiwiBridge"
KB_LIST_TO="$ours/computers" cargo test -p bridge-host --lib --locked -- --ignored --exact keyring::tests::leaves_a_list_for_the_service
there="$HOME/.local/bin/bridge-host"
cp "$host" "$work/second"
printf 2 >>"$work/second"
cp "$host" "$work/third"
printf 3 >>"$work/third"
asks "$host" install
[ "$code" = 0 ] || fail "install deu $code"
cmp -s "$host" "$there" || fail "install não pôs o programa em ~/.local/bin"
is_open || fail "install disse que sim sem a porta aberta"
before=$(pid)
asks "$there" install
[ "$code" = 0 ] || fail "install outra vez deu $code"
[ "$(pid)" = "$before" ] || fail "instalar a mesma versão parou o serviço"
asks "$work/second" install
[ "$code" = 0 ] || fail "atualizar deu $code"
cmp -s "$work/second" "$there" || fail "atualizar não trocou o programa"
is_new "$before" || fail "atualizar não abriu o programa novo"
[ ! -e "$ours/updating.json" ] || fail "a nota da atualização ficou"
mkdir -p "$HOME/.config/systemd/user/$unit.d"
printf '[Service]\nExecStartPre=/bin/sh -c "! cmp -s %s %s"\n' "$work/third" "$there" >"$HOME/.config/systemd/user/$unit.d/no.conf"
asks "$work/third" install
[ "$code" = 1 ] || fail "uma versão que não abre deu $code"
grep -q "voltou a anterior" "$work/said" || fail "não diz que voltou à anterior"
cmp -s "$work/second" "$there" || fail "não voltou ao programa anterior"
soon is_open || fail "a versão anterior não reabriu"
rm -r "${HOME:?}/.config/systemd/user/$unit.d"
systemctl --user daemon-reload
broken="$ours/crossings/$(printf 'a%.0s' {1..32})"
mkdir -p "$broken"
printf '{' >"$broken/state.json"
asks "$there" uninstall
[ "$code" = 1 ] || fail "tirar sem saber se há um agente a mudar deu $code"
[ -e "$there" ] || fail "tirou sem ninguém dizer que sim"
grep -q -- "--anyway" "$work/said" || fail "não diz como tirar sem perguntar"
asks "$there" uninstall --anyway
[ "$code" = 0 ] || fail "tirar o instalado deu $code"
[ ! -e "$there" ] || fail "tirar deixou o programa"
[ -f "$ours/computers/computers.json" ] || fail "tirar levou a lista"

[ -d "$broken" ] || fail "o registro estragado devia continuar lá"
asks "$host" erase --yes
[ "$code" = 7 ] || fail "erase com um registro que não se lê deu $code"
grep -q -- "--set-aside" "$work/said" || fail "erase não diz como pôr o registro de lado"
rm -r "$broken"
asks "$host" install
[ "$code" = 0 ] || fail "install antes de apagar deu $code"
soon is_open || fail "o serviço não abriu antes de apagar"
mkdir -p "$ours/sobras"
printf '{}' >"$ours/sobras/uma.jsonl"
asks "$there" erase --yes
[ "$code" = 7 ] || fail "erase com trabalho da pessoa deu $code"
grep -qF "$ours/sobras" "$work/said" || fail "erase não diz onde está o trabalho"
[ -f "$ours/computers/computers.json" ] || fail "a recusa levou a lista"
soon is_open || fail "a recusa deixou o serviço fechado"
rm -r "$ours/sobras"
asks "$there" erase
[ "$code" = 1 ] || fail "erase sem ninguém dizer que sim deu $code"
[ -f "$ours/computers/computers.json" ] || fail "erase sem um sim levou a lista"
cp "$ours/installed" "$work/installed"
asks "$there" erase --yes
[ "$code" = 0 ] || [ "$code" = 6 ] || fail "erase deu $code"
grep -q "foram apagados" "$work/said" || fail "erase não diz que apagou"
[ "$(ls -A "$ours")" = installed ] || fail "depois de apagar, ficou: $(ls -A "$ours")"
[ -z "$(find "$HOME/.local/share" -maxdepth 1 -name 'KiwiBridge.*')" ] || fail "ficou uma pasta a meio"
[ "$(pid)" = 0 ] || fail "depois de apagar, o serviço ficou aberto"
[ ! -e "$HOME/.config/systemd/user/$unit" ] || fail "depois de apagar, o serviço ficou escrito"
cmp -s "$ours/installed" "$work/installed" || fail "apagar mudou o que diz que programa está instalado"
asks "$there" erase --yes
[ "$code" = 0 ] || fail "erase outra vez deu $code"
grep -q "não tinha dados" "$work/said" || fail "erase outra vez não diz que não havia nada"
KB_LIST_TO="$ours/computers" cargo test -p bridge-host --lib --locked -- --ignored --exact keyring::tests::leaves_a_list_for_the_service
mv "$ours" "$HOME/.local/share/KiwiBridge.apagando-1"
mkdir "$ours"
mv "$HOME/.local/share/KiwiBridge.apagando-1/installed" "$ours/installed"
asks "$there" erase --rest
[ "$code" = 0 ] || [ "$code" = 6 ] || fail "acabar o que ficou a meio deu $code"
[ -z "$(find "$HOME/.local/share" -maxdepth 1 -name 'KiwiBridge.*')" ] || fail "o que ficou a meio não saiu"
asks "$there" uninstall
[ "$code" = 0 ] || fail "depois de apagar, uninstall deu $code"
[ ! -e "$there" ] || fail "depois de apagar, uninstall deixou o programa"
rm -rf "${work:?}"
echo "test-host-terminal: o terminal pede ao serviço sem o parar, um comando tira-o sem fechar os agentes, outro recomeça do zero, e outro apaga os dados."
