#!/usr/bin/env bash
set -euo pipefail
[ "${GITHUB_ACTIONS:-}" = true ] && [ "$(uname -s)" = Linux ] || { echo "two-computers: abre dois bridge-host na rede e um GitHub falso, só corre no CI." >&2; exit 2; }
cd "$(dirname "$0")/../tauri"
work=$(mktemp -d "$RUNNER_TEMP/two-computers.XXXXXX")
door=""
stop() {
  pkill -x bridge-accounts || true
  [ -z "$door" ] || kill -CONT "$door" 2>/dev/null || true
  [ -z "$door" ] || kill "$door" 2>/dev/null || true
  wait || true
}
trap 'stop; rm -rf "${work:?}"' EXIT
fail() {
  echo "two-computers: $1" >&2
  tail -n 40 "$work"/*.log >&2 || true
  sudo ss -lntp '( sport = :443 or sport = :8443 )' >&2 || true
  exit 1
}
origin=https://localhost:8443
github=127.0.4.43
mkdir "$work/bin" "$work/secrets" "$work/computers"
../scripts/get-caddy.sh "$work/bin"
sudo setcap cap_net_bind_service=+ep "$work/bin/caddy"
cargo build -p bridge-accounts --bin bridge-accounts --locked
cargo build -p bridge-prova --bin fake-claude --locked
KIWIBRIDGE_ACCOUNTS="$origin" cargo build -p bridge-host --bin bridge-host --locked
cp target/debug/bridge-host "$work/bin/"

printf '2a%.0s' {1..32} >"$work/secrets/account-key"
printf '3b%.0s' {1..32} >"$work/secrets/relay-key"
echo KB_PORT=8700 >"$work/secrets/place"
for app in github google google-codes; do
  printf 'id-%s\nSECRETAPP\n' "$app" >"$work/secrets/$app"
done
export KB_ORIGIN="$origin" KB_PORT=8700 KB_RELAY_PORT=8701 KB_RELAY_TOTAL_KB=7500 KB_RELAY_SLOW_KB=256 KB_ACCOUNT_MONTH_GB=200 KB_MONTH_GB=20000 KB_HTTP_PORT=8080 KB_FOLDER="$work/accounts"
export CREDENTIALS_DIRECTORY="$work/secrets" XDG_DATA_HOME="$work/caddy" XDG_CONFIG_HOME="$work/caddy"
cat accounts/front/Caddyfile - >"$work/Caddyfile" <<P

github.com {
	bind $github
	tls internal
	redir /login/oauth/authorize "$origin/back/github?code=one&state={query.state}"
	respond /login/device/code \`{"device_code":"one","user_code":"AB-CD","verification_uri":"https://github.com/login/device","expires_in":900,"interval":1}\` 200
	respond /login/oauth/access_token \`{"access_token":"one","token_type":"bearer"}\` 200
}

api.github.com {
	bind $github
	tls internal
	respond /user \`{"id":1,"login":"pessoa"}\` 200
	respond /applications/* 204
}
P
"$work/bin/caddy" run --adapter caddyfile --config "$work/Caddyfile" >"$work/door.log" 2>&1 &
door=$!
root="$work/caddy/caddy/pki/authorities/local/root.crt"
answers() {
  curl -s --cacert "$root" --resolve "$1:443:$github" -o /dev/null "$2"
}
for _ in {1..100}; do
  answers api.github.com https://api.github.com/user && answers github.com "$origin/" && break
  sleep 0.2
done
answers api.github.com https://api.github.com/user || fail "o GitHub falso não abriu"

(cat /etc/hosts; echo "$github github.com api.github.com") >"$work/hosts"
export SSL_CERT_FILE="$root"
sudo --preserve-env=KB_ORIGIN,KB_PORT,KB_ACCOUNT_MONTH_GB,KB_MONTH_GB,KB_FOLDER,CREDENTIALS_DIRECTORY,SSL_CERT_FILE \
  unshare --mount --propagation private sh -c 'mount --bind "$1" /etc/hosts && exec setpriv --reuid "$2" --regid "$3" --clear-groups "$4"' \
  sh "$work/hosts" "$(id -u)" "$(id -g)" "$PWD/target/debug/bridge-accounts" >"$work/server.log" 2>&1 &
unset SSL_CERT_FILE
for _ in {1..100}; do
  [ "$(curl -s --cacert "$root" -o /dev/null -w '%{http_code}' "$origin/go/x")" = 400 ] && break
  sleep 0.2
done
[ "$(curl -s --cacert "$root" -o /dev/null -w '%{http_code}' "$origin/go/x")" = 400 ] || fail "o servidor de contas não abriu"
KB_PLACE="$work/secrets" ./target/debug/bridge-accounts allow-next || fail "o servidor não abriu a porta à conta de teste"
if grep -q "$github" /etc/hosts; then fail "o GitHub falso saiu do processo do servidor"; fi

KB_REAL_HOST="$work/bin/bridge-host" KB_FAKE_CLAUDE="$PWD/target/debug/fake-claude" KB_TWO_ROOT="$root" KB_TWO_FOLDER="$work/computers" KB_TWO_DOOR="$door" \
  cargo test -p bridge-host --lib --locked -- --ignored --nocapture --exact keyring::tests::two_computers::two_real_computers_enter_join_and_use_each_other_until_one_forgets \
  || fail "a prova dos dois computadores falhou"
echo "two-computers: dois programas verdadeiros entram, juntam-se, usam-se e esquecem-se."
