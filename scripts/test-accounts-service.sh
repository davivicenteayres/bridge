#!/usr/bin/env bash
set -euo pipefail
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "test-accounts-service: instala serviços, só corre no CI." >&2; exit 2; }
from=$(cd "${1:?"diz a pasta do pacote"}" && pwd)
cd "$(dirname "$0")/../tauri"
work=$(mktemp -d)
why_no_door() {
  echo "test-accounts-service: quem tem as portas, e o que a porta de entrada diz sem a regra do log:"
  sudo ss -lntup '( sport = :81 or sport = :444 )'
  sudo systemctl stop bridge-door
  sed '/^\t\t\(include\|exclude\) /d' accounts/front/Caddyfile >"$work/loud"
  sudo env KB_ORIGIN=https://localhost:444 KB_HTTP_PORT=81 KB_PORT=8700 KB_RELAY_PORT=8701 XDG_DATA_HOME="$work/door" XDG_CONFIG_HOME="$work/door" \
    timeout 10 "$work/caddy" run --adapter caddyfile --config "$work/loud" 2>&1 | tail -20
}
fail() {
  echo "test-accounts-service: $1" >&2
  [ ! -f "${said:-}" ] || { echo "o instalador disse:"; cat "$said"; } >&2
  sudo systemctl status --no-pager bridge-accounts bridge-door bridge-relay >&2 || true
  sudo journalctl --no-pager -u bridge-accounts -u bridge-door -u bridge-relay >&2 || true
  why_no_door >&2 || true
  exit 1
}
(cd "$from" && sha256sum -c bridge-servidor.tar.gz.sha256)
tar -xzf "$from/bridge-servidor.tar.gz" -C "$work"
setup="$work/bridge-servidor/bridge-servidor"
ln -s bridge-servidor/caddy "$work/caddy"
said="$work/said"
web=11112222-web.apps.googleusercontent.com
codes=11112222-codes.apps.googleusercontent.com
secret() {
  printf 'SECRETAPP-%s-0123456789' "$1"
}
quiet() {
  if grep -E 'SECRETAPP|Iv23liTESTTESTTEST|11112222' "$said"; then fail "o instalador mostrou o que foi colado"; fi
}
sudo test ! -e /etc/bridge-accounts || fail "já havia um servidor aqui"
printf 'isto nao\n' | sudo "$setup" instalar >"$said" 2>&1 && fail "aceitou um endereço errado"
grep -q 'não é um endereço' "$said" || fail "não disse que o endereço está errado"
sed 's#^KB_ORIGIN=.*#KB_ORIGIN=https://localhost:444#' accounts/front/place.example | grep -v KB_MONTH_GB | cat - <(echo KB_HTTP_PORT=81) | sudo tee /etc/bridge-accounts/place >/dev/null
printf '%s\n' "$(secret github)" Iv23liTESTTESTTEST "$(secret github)" nao | sudo "$setup" instalar >"$said" 2>&1 && fail "criou a chave sem perguntar"
quiet
printf 'nao\n' | sudo "$setup" instalar >"$said" 2>&1 || { cat "$said"; fail "não instalou sem o Google"; }
quiet
cat "$said"
grep -q 'Gravado: account-key, 64 letras' "$said" || fail "não criou a chave das contas"
sudo grep -q '^KB_MONTH_GB=20000$' /etc/bridge-accounts/place || fail "não completou o que faltava no place"
for name in account-key relay-key github google google-codes; do
  [ "$(sudo stat -c '%a %U' "/etc/bridge-accounts/$name")" = "600 root" ] || fail "$name não é só do root"
done
printf '%s\n' "$web" "$(secret web)" "$web" | sudo bridge-servidor trocar google >"$said" 2>&1 && fail "aceitou o mesmo cliente do Google duas vezes"
quiet
sudo test ! -s /etc/bridge-accounts/google || fail "gravou só metade do Google"
printf '%s\n' "$web" "$(secret web)" "$codes" "$(secret codes)" | sudo bridge-servidor trocar google >"$said" 2>&1 || { cat "$said"; fail "não juntou o Google"; }
quiet
sudo cat /etc/bridge-accounts/account-key | sudo bridge-servidor repor-chave >"$said" 2>&1 && fail "passou por cima da chave das contas"
sums() {
  sudo sh -c 'cd /etc/bridge-accounts && sha256sum account-key relay-key github google google-codes place'
}
kept=$(sums)
sudo systemd-analyze verify /etc/systemd/system/bridge-accounts.service /etc/systemd/system/bridge-door.service /etc/systemd/system/bridge-relay.service || fail "um serviço está mal escrito"
sudo cat /etc/bridge-accounts/account-key | sudo bridge-servidor conferir-chave >"$said" 2>&1 || fail "não reconheceu a cópia da chave"
printf '%064d\n' 0 | sudo bridge-servidor conferir-chave >"$said" 2>&1 && fail "aceitou uma cópia errada da chave"
sudo cp -r "$work/bridge-servidor" "$work/broken"
printf '#!/bin/sh\necho novo >"$KB_FOLDER/usage"\necho novo >"$KB_FOLDER/novo"\nexit 1\n' | sudo tee "$work/broken/bridge-accounts" >/dev/null
sudo "$work/broken/bridge-servidor" instalar </dev/null >"$said" 2>&1 && fail "aceitou uma versão que não abre"
grep -q 'a de antes voltou' "$said" || { cat "$said"; fail "não voltou à versão de antes"; }
sudo test ! -e /var/lib/private/bridge-accounts/novo || fail "o que a versão nova gravou ficou"
sudo test ! -e /var/lib/private/bridge-accounts.antes || fail "a cópia das contas ficou no disco"
sudo install -m 755 "$work/broken/bridge-accounts" /usr/local/bin/bridge-accounts
sudo "$work/broken/bridge-servidor" instalar </dev/null >"$said" 2>&1 && fail "aceitou outra vez a que não abre"
grep -q 'a de antes voltou' "$said" || { cat "$said"; fail "uma atualização cortada a meio perdeu a versão boa"; }
sudo systemctl stop bridge-accounts
held=$(sudo stat -c %i /var/lib/private/bridge-accounts)
sudo mv /var/lib/private/bridge-accounts /var/lib/private/bridge-accounts.antes
sudo mkdir -m 700 /var/lib/private/bridge-accounts /var/lib/private/bridge-accounts.falhou
sudo "$setup" instalar </dev/null >"$said" 2>&1 || { cat "$said"; fail "não repôs as contas de uma atualização cortada"; }
[ "$(sudo stat -c %i /var/lib/private/bridge-accounts)" = "$held" ] || fail "perdeu as contas de uma atualização cortada"
sudo systemctl stop bridge-accounts bridge-door
sudo mkdir -m 700 /var/lib/private/bridge-accounts.antes
sudo "$setup" instalar </dev/null >"$said" 2>&1 || { cat "$said"; fail "não instalou por cima de uma cópia velha"; }
[ "$(sudo stat -c %i /var/lib/private/bridge-accounts)" = "$held" ] || fail "uma cópia velha passou por cima das contas"
sudo bridge-servidor instalar </dev/null >"$said" 2>&1 && fail "instalou sem pacote"
sudo "$setup" instalar </dev/null >"$said" 2>&1 || { cat "$said"; fail "instalar outra vez estragou"; }
[ "$(sums)" = "$kept" ] || fail "instalar outra vez mudou os segredos"
printf '%s\n' Iv23liTESTTESTTEST "$(secret other)" | sudo bridge-servidor trocar github >"$said" 2>&1 || { cat "$said"; fail "não trocou o segredo do GitHub"; }
quiet
sudo bridge-servidor trocar account-key >"$said" 2>&1 && fail "deixou trocar a chave das contas"
sudo bridge-servidor atualizar v0 "$(printf '%064d' 0)" >"$said" 2>&1 && fail "atualizou para o que não existe"
sudo bridge-servidor ver || fail "o servidor não ficou de pé"
sleep 1
since=$(date "+%F %T")
sudo systemctl restart bridge-accounts
answers() {
  for _ in {1..60}; do
    [ "$(curl -ks -o /dev/null -w '%{http_code}' https://localhost:444/go/x || true)" = 400 ] && return 0
    sleep 0.5
  done
  return 1
}
counts() {
  sudo journalctl --no-pager -o cat --since "$since" -u bridge-accounts | grep -c '0 contas' || true
}
pid() {
  systemctl show -P MainPID "$1"
}
answers || fail "o servidor não responde pela porta de entrada"
[ "$(counts)" = 1 ] || fail "o servidor não escreveu as contagens"
relays() {
  for _ in {1..90}; do
    [ "$(curl -ks -o /dev/null -w '%{http_code}' https://localhost:444/ping || true)" = 200 ] && [ -n "$(sudo ss -Hlun 'sport = :7842')" ] && return 0
    sleep 0.5
  done
  return 1
}
relays || fail "o relé não responde, ou não abriu a 7842"
curl -kisN --http1.1 --max-time 120 -H 'Connection: Upgrade' -H 'Upgrade: websocket' -H 'Sec-WebSocket-Version: 13' \
  -H 'Sec-WebSocket-Key: AAAAAAAAAAAAAAAAAAAAAA==' -H 'Sec-WebSocket-Protocol: iroh-relay-v2, iroh-relay-v1' \
  https://localhost:444/relay >"$work/held" 2>/dev/null &
held=$!
for _ in {1..20}; do grep -qa '^HTTP/1.1 101' "$work/held" && break; sleep 0.25; done
grep -qa '^HTTP/1.1 101' "$work/held" || fail "o relé não abriu a ligação que fica aberta"
kill -0 "$held" || fail "a ligação fechou antes de o relé cair"
sudo systemctl kill -s KILL bridge-relay
wait "$held" || true
sleep 1
relays || fail "o relé caiu com uma ligação aberta e não voltou"
for service in bridge-accounts bridge-door bridge-relay; do
  before=$(pid "$service")
  [ "$(ps -o user= -p "$before")" != root ] || fail "$service corre como root"
  sudo systemctl kill -s KILL "$service"
  for _ in {1..60}; do
    now=$(pid "$service")
    [ "$now" != 0 ] && [ "$now" != "$before" ] && break
    sleep 0.5
  done
  [ "$now" != 0 ] && [ "$now" != "$before" ] || fail "$service não voltou a abrir"
  answers || fail "depois de $service cair, ninguém responde"
  relays || fail "depois de $service cair, o relé não responde"
done
[ "$(counts)" = 2 ] || fail "as contas não abriram outra vez depois da queda"
if sudo journalctl --no-pager -u bridge-accounts -u bridge-door -u bridge-relay | grep -E 'SECRET|PRIVATE KEY'; then fail "um segredo foi para o journal"; fi
for name in account-key relay-key; do
  if sudo journalctl --no-pager -u bridge-accounts -u bridge-door -u bridge-relay | grep -qF "$(sudo cat "/etc/bridge-accounts/$name")"; then fail "$name foi para o journal"; fi
done
for service in bridge-accounts bridge-door bridge-relay; do
  echo "memória de $service: $(($(systemctl show -P MemoryCurrent "$service") / 1048576)) MB, no pico $(($(systemctl show -P MemoryPeak "$service") / 1048576)) MB"
done
ssh-keygen -q -t ed25519 -N '' -f "$work/enter"
sudo install -d -m 700 /root/.ssh
sudo tee -a /root/.ssh/authorized_keys <"$work/enter.pub" >/dev/null
sudo systemctl start ssh
echo "root:$(openssl rand -hex 16)" | sudo chpasswd
sudo passwd -l root >/dev/null
[ "$(ssh -i "$work/enter" -o IdentitiesOnly=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null root@localhost id -u)" = 0 ] || fail "sem senha de root, a chave já não entra"
printf 'nao\n' | sudo bridge-servidor desfazer | grep -q 'Nada mudou' || fail "desfez sem o sim"
saved=$(sudo cat /etc/bridge-accounts/account-key)
printf 'apagar\n' | sudo bridge-servidor desfazer || fail "não desfez"
printf 'curta\n' | sudo "$setup" repor-chave >"$said" 2>&1 && fail "aceitou uma chave curta"
printf '%s\n' "$saved" | sudo "$setup" repor-chave >"$said" 2>&1 || { cat "$said"; fail "não repôs a chave"; }
grep -qF "$saved" "$said" && fail "mostrou a chave das contas"
printf '%s\n' "$saved" | sudo "$setup" conferir-chave >"$said" 2>&1 || fail "a chave reposta não é a mesma"
printf 'apagar\n' | sudo "$setup" desfazer || fail "não desfez pela segunda vez"
for left in /etc/bridge-accounts /var/lib/private/bridge-accounts /var/lib/private/bridge-door /usr/local/bin/bridge-accounts /usr/local/bin/bridge-servidor /etc/systemd/system/bridge-relay.service; do
  sudo test ! -e "$left" || fail "desfazer deixou $left"
done
rm -rf "${work:?}" 2>/dev/null || sudo rm -rf "${work:?}"
echo "test-accounts-service: os três serviços abrem sem root, voltam depois de cair e não escrevem segredos. O instalador instala, volta atrás e desfaz."
