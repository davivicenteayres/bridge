#!/usr/bin/env bash
set -euo pipefail
whole=
[ "${GITHUB_ACTIONS:-}" = true ] && [ "$(uname -s)" = Linux ] || { echo "two-computers: abre dois bridge-host na rede, só corre no CI." >&2; exit 2; }
cd "$(dirname "$0")/../tauri"
work=$(mktemp -d "$RUNNER_TEMP/two-computers.XXXXXX")
door=""
server=""
stop() {
  [ -z "$server" ] || kill "$server" 2>/dev/null || true
  [ -z "$door" ] || kill -CONT "$door" 2>/dev/null || true
  [ -z "$door" ] || kill "$door" 2>/dev/null || true
  wait || true
}
trap 'stop; rm -rf "${work:?}"; [ -n "$whole" ] || exit 1' EXIT
fail() {
  echo "two-computers: $1" >&2
  tail -n 40 "$work"/*.log >&2 || true
  sudo ss -lntp '( sport = :8443 or sport = :8700 )' >&2 || true
  exit 1
}
origin=https://localhost:8443
export KB_ORIGIN="$origin" KB_PORT=8700 XDG_DATA_HOME="$work/caddy" XDG_CONFIG_HOME="$work/caddy"
mkdir "$work/bin" "$work/computers"
../scripts/get-caddy.sh "$work/bin"
cargo build -p fake-accounts --bin fake-accounts --locked
cargo build -p bridge-prova --bin fake-claude --locked
KIWIBRIDGE_ACCOUNTS="$origin" cargo build -p bridge-host --bin bridge-host --locked
cp target/debug/bridge-host "$work/bin/"

before=b298f41396b5ead1d77750cb3bdcb3ec66d9edb7
git fetch -q --depth 1 origin "$before"
mkdir "$work/before"
git -C .. archive "$before" | tar -x -C "$work/before"
(cd "$work/before/tauri" && KIWIBRIDGE_ACCOUNTS="$origin" CARGO_TARGET_DIR="$work/before/target" cargo build -p bridge-host --bin bridge-host --locked)
cp "$work/before/target/debug/bridge-host" "$work/bin/bridge-host-before"

"$work/bin/caddy" run --adapter caddyfile --config fake-accounts/Caddyfile >"$work/door.log" 2>&1 &
door=$!
root="$work/caddy/caddy/pki/authorities/local/root.crt"
./target/debug/fake-accounts "$origin" "$KB_PORT" pessoa >"$work/server.log" 2>&1 &
server=$!
answers() {
  [ "$(curl -s --cacert "$root" -o /dev/null -w '%{http_code}' "$origin/go/x")" = 400 ]
}
for _ in {1..100}; do
  answers && break
  sleep 0.2
done
answers || fail "o servidor imitado não abriu"

for proof in two_real_computers_enter_join_and_use_each_other_until_one_forgets a_copied_computer_is_caught_with_the_server_silent_and_the_good_one_comes_back an_update_on_one_side_at_a_time_and_the_way_back_lose_nothing; do
  KB_REAL_HOST="$work/bin/bridge-host" KB_BEFORE_HOST="$work/bin/bridge-host-before" KB_FAKE_CLAUDE="$PWD/target/debug/fake-claude" KB_TWO_ROOT="$root" KB_TWO_FOLDER="$work/computers" KB_TWO_DOOR="$door" \
    cargo test -p bridge-host --lib --locked -- --ignored --nocapture --exact "keyring::tests::two_computers::$proof" 2>&1 | tee "$work/said" \
    || fail "a prova dos dois computadores falhou: $proof"
  grep -q "1 passed" "$work/said" || fail "a prova não correu: $proof"
done
echo "two-computers: dois programas verdadeiros entram, juntam-se, usam-se, atualizam-se, voltam atrás e esquecem-se."
whole=yes
