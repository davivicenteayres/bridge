#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../tauri"
version=2.11.9
sum=0e85544340290a16ce4bfb76fe7d65e9de1bf3a6e67f5ccfff30b30d27ea4c73e078077b7bf3e58ae60b6b12e44327705287059c775bca5782e8ee85ea7edd75
work=$(mktemp -d)
door=""
server=""
stop() {
  [ -z "$1" ] || { kill "$1" 2>/dev/null && wait "$1" 2>/dev/null; } || true
}
trap 'stop "$door"; stop "$server"; rm -rf "${work:?}"' EXIT
fail() {
  echo "test-accounts-log: $1" >&2
  cat "$work"/*.log >&2 || true
  exit 1
}
name="caddy_${version}_linux_amd64.tar.gz"
curl -fsSL --retry 3 -o "$work/$name" "https://github.com/caddyserver/caddy/releases/download/v$version/$name"
echo "$sum  $work/$name" | sha512sum -c --quiet
mkdir "$work/bin" "$work/secrets"
tar -xzf "$work/$name" -C "$work/bin" caddy
cargo build -p bridge-accounts --bin bridge-accounts --locked
printf '2a%.0s' {1..32} >"$work/secrets/account-key"
for app in github google google-codes; do
  printf 'id-%s\nSECRETAPP\n' "$app" >"$work/secrets/$app"
done
export KB_ORIGIN=https://localhost:8443 KB_PORT=8700 KB_HTTP_PORT=8080 KB_FOLDER="$work/accounts"
export CREDENTIALS_DIRECTORY="$work/secrets" XDG_DATA_HOME="$work/caddy" XDG_CONFIG_HOME="$work/caddy"
person=127.0.0.77
ask() {
  curl -ks --interface "$person" --resolve localhost:8443:127.0.0.1 -o "$work/body" -w '%{http_code}' "$@" || true
}
open_door() {
  "$work/bin/caddy" run --adapter caddyfile --config "$1" >"$2" 2>&1 &
  door=$!
  for _ in {1..100}; do
    [ "$(ask "$KB_ORIGIN/")" = 000 ] || return 0
    sleep 0.2
  done
  fail "a porta de entrada não abriu"
}
visit() {
  [ "$(ask "$KB_ORIGIN/go/SECRETTICKET")" = "$1" ] || fail "/go não deu $1"
  [ "$(ask -H 'cookie: __Host-kb-login=SECRETCOOKIE' "$KB_ORIGIN/back/github?code=SECRETCODE&state=SECRETSTATE")" = "$1" ] || fail "/back não deu $1"
  [ "$(ask -d SECRETBODY -H 'x-bridge-from: SECRETFROM' "$KB_ORIGIN/v1/account")" = "$2" ] || fail "/v1 não deu $2"
}
leaks() {
  grep -aE "SECRET|$person" "$1"
}

./target/debug/bridge-accounts >"$work/server.log" 2>&1 &
server=$!
open_door accounts/front/Caddyfile "$work/door.log"
visit 400 401
stop "$server"
server=""
visit 502 502
stop "$door"
door=""
grep -q "0 contas" "$work/server.log" || fail "o servidor não disse as contagens"
for log in "$work/server.log" "$work/door.log"; do
  if leaks "$log"; then fail "$(basename "$log") guarda o que não devia"; fi
done

python3 -u - <<'P' >"$work/echo.log" 2>&1 &
import http.server
class Echo(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        said = ",".join(self.headers.get_all("x-forwarded-for") or []).encode()
        self.send_response(200)
        self.send_header("content-length", str(len(said)))
        self.end_headers()
        self.wfile.write(said)
http.server.HTTPServer(("127.0.0.1", 8700), Echo).serve_forever()
P
server=$!
sed '/^\t\tinclude /d' accounts/front/Caddyfile >"$work/loud"
open_door "$work/loud" "$work/loud.log"
for _ in {1..50}; do
  [ "$(ask -H 'x-forwarded-for: 203.0.113.9' "$KB_ORIGIN/")" = 200 ] && break
  sleep 0.2
done
[ "$(cat "$work/body")" = "$person" ] || fail "o endereço que a pessoa inventa chega ao servidor: $(cat "$work/body")"
stop "$server"
server=""
visit 502 502
stop "$door"
door=""
leaks "$work/loud.log" >/dev/null || fail "sem a regra do log nada aparece, e o teste não prova nada"
echo "test-accounts-log: nem a porta de entrada nem o servidor guardam endereço, bilhete, código ou state."
