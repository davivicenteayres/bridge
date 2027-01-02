#!/usr/bin/env bash
set -euo pipefail
whole=
[ "${GITHUB_ACTIONS:-}" = true ] && [ "$(uname -s)" = Linux ] || { echo "long-away: muda a rede da máquina, só corre no Linux do CI." >&2; exit 2; }
bin=$(cd "$1" && pwd)
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d "$RUNNER_TEMP/long-away.XXXXXX")
chmod 755 "$work"
mkdir "$work/computers" "$work/caddy" "$work/log"
chmod 755 "$bin"/*
fail() {
  echo "long-away: $1" >&2
  tail -n 60 "$work"/log/*.log >&2 || true
  exit 1
}
ns() { sudo ip netns exec "$@"; }
trap 'sudo pkill -f "$bin/" || true; rm -rf "${work:?}" || true; [ -n "$whole" ] || exit 1' EXIT

sudo ip link add name street type bridge
sudo ip addr add 10.88.0.1/24 dev street
sudo ip link set street up
for one in away router router2 casa; do
  sudo ip netns add "$one"
  ns "$one" ip link set lo up
done
for one in "away 5" "router 2" "router2 3"; do
  name=${one% *}
  sudo ip link add "s-$name" type veth peer name wan netns "$name"
  sudo ip link set "s-$name" master street
  sudo ip link set "s-$name" up
  ns "$name" ip addr add "10.88.0.${one#* }/24" dev wan
  ns "$name" ip link set wan up
  ns "$name" ip route add default via 10.88.0.1
done
sudo iptables -P FORWARD ACCEPT
for one in router router2; do
  ns "$one" sysctl -qw net.ipv4.ip_forward=1
  ns "$one" iptables -t nat -A POSTROUTING -o wan -j MASQUERADE
  ns "$one" iptables -P FORWARD DROP
  ns "$one" iptables -A FORWARD -i lan -o wan -j ACCEPT
  ns "$one" iptables -A FORWARD -i wan -o lan -m conntrack --ctstate ESTABLISHED,RELATED -j ACCEPT
done
ns router ip link add lan type veth peer name eth0 netns casa
ns router ip addr add 10.77.0.1/24 dev lan
ns router ip link set lan up
ns casa ip addr add 10.77.0.2/24 dev eth0
ns casa ip link set eth0 up
ns casa ip route add default via 10.77.0.1

origin=https://bridge.internal:8443
echo "10.88.0.1 bridge.internal" | sudo tee -a /etc/hosts >/dev/null
XDG_DATA_HOME="$work/caddy" XDG_CONFIG_HOME="$work/caddy" "$bin/caddy" run --adapter caddyfile --config "$here/two-houses.caddy" >"$work/log/door.log" 2>&1 &
"$bin/fake-accounts" "$origin" 8700 pessoa >"$work/log/server.log" 2>&1 &
root="$work/caddy/caddy/pki/authorities/local/root.crt"
answers() { [ "$(ns "$1" curl -s --max-time 5 --cacert "$root" -o /dev/null -w '%{http_code}' "$origin/go/x")" = 400 ]; }
for _ in {1..50}; do
  answers casa && break
  sleep 0.2
done
answers casa || fail "de casa não se chega ao servidor"
answers away || fail "de fora não se chega ao servidor"

mkdir "$work/away"
for program in "$bin/bridge-host" "$(command -v curl)"; do
  to="$work/away/$(basename "$program")"
  cat >"$to" <<P
#!/bin/sh
exec sudo ip netns exec away setpriv --reuid $(id -u) --regid $(id -g) --init-groups env HOME="\$HOME" XDG_DATA_HOME="\$XDG_DATA_HOME" XDG_RUNTIME_DIR="\$XDG_RUNTIME_DIR" KB_FAKE_CLAUDE_HOME="\$KB_FAKE_CLAUDE_HOME" SSL_CERT_FILE="\$SSL_CERT_FILE" "$program" "\$@"
P
  chmod 755 "$to"
done
(
  now=first
  while sleep 0.2; do
    wanted=$(cat "$work/computers/road" 2>/dev/null || true)
    [ -n "$wanted" ] && [ "$wanted" != "$now" ] || continue
    case "$wanted" in
      away) ns casa ip link set eth0 down ;;
      second)
        ns router ip link set lan netns router2
        ns router2 ip addr add 10.77.0.1/24 dev lan
        ns router2 ip link set lan up
        ns casa ip link set eth0 up
        ns casa ip route replace default via 10.77.0.1
        answers casa || wanted="sem caminho"
        ;;
      dead) ns router2 ip link set wan down ;;
      alive)
        ns router2 ip link set wan up
        ns router2 ip route replace default via 10.88.0.1
        answers casa || wanted="sem caminho"
        ;;
    esac
    now=$wanted
    echo "$now" >"$work/computers/road-now"
  done
) &
ns casa setpriv --reuid "$(id -u)" --regid "$(id -g)" --init-groups env HOME="$HOME" PATH="$PATH" \
  KB_TEST_LONG_GONE=1 KB_REAL_HOST="$bin/bridge-host" KB_HOST_AWAY="$work/away/bridge-host" KB_FAKE_CLAUDE="$bin/fake-claude" KB_TWO_ROOT="$root" KB_TWO_FOLDER="$work/computers" \
  "$bin/host-tests" --ignored --nocapture --exact keyring::tests::long_away::a_computer_that_was_long_away_links_itself_again_wherever_it_opens | tee "$work/log/said.log" \
  || fail "a prova falhou"
grep -q "1 passed" "$work/log/said.log" || fail "a prova não correu"
echo "long-away: quem manda volta depois de muito tempo, noutro lugar, e liga-se sozinho."
whole=yes
