#!/usr/bin/env bash
set -euo pipefail
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "test-accounts-service: instala serviços, só corre no CI." >&2; exit 2; }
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
  sudo systemctl status --no-pager bridge-accounts bridge-door bridge-relay >&2 || true
  sudo journalctl --no-pager -u bridge-accounts -u bridge-door -u bridge-relay >&2 || true
  why_no_door >&2 || true
  exit 1
}
../scripts/get-caddy.sh "$work"
cargo build -p bridge-accounts -p bridge-relay --bins --locked
sudo install -m 755 "$work/caddy" target/debug/bridge-accounts target/debug/bridge-relay /usr/local/bin/
sudo install -d -m 755 /etc/bridge-accounts
sudo install -m 644 accounts/front/Caddyfile /etc/bridge-accounts/
sed 's#^KB_ORIGIN=.*#KB_ORIGIN=https://localhost:444#' accounts/front/place.example | cat - <(echo KB_HTTP_PORT=81) | sudo tee /etc/bridge-accounts/place >/dev/null
printf '2a%.0s' {1..32} | sudo install -m 600 /dev/stdin /etc/bridge-accounts/account-key
printf '2b%.0s' {1..32} | sudo install -m 600 /dev/stdin /etc/bridge-accounts/relay-key
for app in github google google-codes; do
  printf 'id-%s\nSECRETAPP\n' "$app" | sudo install -m 600 /dev/stdin "/etc/bridge-accounts/$app"
done
sudo install -m 644 accounts/front/*.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemd-analyze verify /etc/systemd/system/bridge-accounts.service /etc/systemd/system/bridge-door.service /etc/systemd/system/bridge-relay.service || fail "um serviço está mal escrito"
sudo timeout 90 systemctl start bridge-accounts bridge-door || fail "os serviços não abriram"
answers() {
  for _ in {1..60}; do
    [ "$(curl -ks -o /dev/null -w '%{http_code}' https://localhost:444/go/x || true)" = 400 ] && return 0
    sleep 0.5
  done
  return 1
}
counts() {
  sudo journalctl --no-pager -o cat -u bridge-accounts | grep -c '0 contas' || true
}
pid() {
  systemctl show -P MainPID "$1"
}
answers || fail "o servidor não responde pela porta de entrada"
[ "$(counts)" = 1 ] || fail "o servidor não escreveu as contagens"
sudo timeout 90 systemctl start bridge-relay || fail "o relé não abriu"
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
if sudo journalctl --no-pager -u bridge-accounts -u bridge-door -u bridge-relay | grep -E 'SECRET|2a2a2a|2b2b2b|PRIVATE KEY'; then fail "um segredo foi para o journal"; fi
sudo systemctl stop bridge-relay bridge-door bridge-accounts
rm -rf "${work:?}"
echo "test-accounts-service: os três serviços abrem sem root, voltam depois de cair e não escrevem segredos."
