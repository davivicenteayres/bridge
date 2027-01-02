#!/usr/bin/env bash
in_router() { ip netns exec router "$@"; }
in_casa() { ip netns exec casa "$@"; }
router_gives() {
  in_router iptables -t nat -F POSTROUTING
  in_router iptables -t nat -A POSTROUTING -o wan -j MASQUERADE "$@"
  in_router conntrack -F >/dev/null 2>&1
}
plugs_into() {
  ip -n "$1" link set lan netns "$2"
  ip -n "$2" addr add "$3.1/24" dev lan
  ip -n "$2" link set lan up
  ip -n casa addr flush dev eth0
  ip -n casa addr add "$3.2/24" dev eth0
  ip -n casa link set eth0 up
  ip -n casa route add default via "$3.1"
  python3 "$work/hears.py" 10.88.0.1 47004 8 >"$work/computers/road-seen" &
  ear=$!
  sleep 1
  in_casa python3 "$work/calls.py" 10.88.0.1 47004
  wait "$ear"
  chmod 644 "$work/computers/road-seen"
}
builds_the_houses() {
  ip netns add router
  ip netns add router2
  ip netns add casa
  ip link add internet type veth peer name wan netns router
  ip link add internet2 type veth peer name wan netns router2
  ip link add lan netns router type veth peer name eth0 netns casa
  ip addr add 10.88.0.1/24 dev internet
  ip link set internet up
  ip -n router addr add 10.88.0.2/24 dev wan
  ip -n router addr add 10.77.0.1/24 dev lan
  ip -n casa addr add 10.77.0.2/24 dev eth0
  ip link add name street type bridge
  ip addr del 10.88.0.1/24 dev internet
  ip link set internet master street
  ip link set internet2 master street
  ip addr add 10.88.0.1/24 dev street
  ip link set street up
  ip link set internet2 up
  ip -n router2 addr add 10.88.0.3/24 dev wan
  for at in "router2 lo" "router2 wan" "router lo" "router wan" "router lan" "casa lo" "casa eth0"; do
    ip -n "${at% *}" link set "${at#* }" up
  done
  ip -n router route add default via 10.88.0.1
  ip -n router2 route add default via 10.88.0.1
  ip -n casa route add default via 10.77.0.1
  sysctl -qw net.ipv4.ip_forward=1
  iptables -P FORWARD ACCEPT
  in_router sysctl -qw net.ipv4.ip_forward=1
  router_gives
  in_router iptables -P FORWARD DROP
  in_router iptables -P INPUT DROP
  in_router iptables -A FORWARD -i lan -o wan -j ACCEPT
  in_router iptables -A FORWARD -i wan -o lan -m conntrack --ctstate ESTABLISHED,RELATED -j ACCEPT
  ip netns exec router2 sysctl -qw net.ipv4.ip_forward=1
  ip netns exec router2 iptables -t nat -A POSTROUTING -o wan -j MASQUERADE
  ip netns exec router2 iptables -P FORWARD DROP
  ip netns exec router2 iptables -P INPUT DROP
  ip netns exec router2 iptables -A FORWARD -i lan -o wan -j ACCEPT
  ip netns exec router2 iptables -A FORWARD -i wan -o lan -m conntrack --ctstate ESTABLISHED,RELATED -j ACCEPT
}
opens_the_server() {
  XDG_DATA_HOME="$work/caddy" XDG_CONFIG_HOME="$work/caddy" "$work/bin/caddy" run --adapter caddyfile --config "$work/bin/two-houses.caddy" >"$work/log/door.log" 2>&1 &
  "$work/bin/fake-accounts" "$origin" 8700 pessoa >"$work/log/server.log" 2>&1 &
  root="$work/caddy/caddy/pki/authorities/local/root.crt"
  mine="$work/caddy/caddy/certificates/local/bridge.internal/bridge.internal"
  for _ in {1..100}; do
    [ -s "$root" ] && [ -s "$mine.key" ] && [ -s "$mine.crt" ] && break
    sleep 0.2
  done
  [ -s "$mine.key" ] || fail "o Caddy não fez o certificado"
  "$work/bin/open_relay" "$origin" 8701 10.88.0.1:7842 "$mine.crt" "$mine.key" "$work/computers/relayed" >"$work/log/relay.log" 2>&1 &
  for _ in {1..50}; do [ -s "$work/computers/relayed" ] && break; sleep 0.2; done
  [ -s "$work/computers/relayed" ] || fail "o relé não abriu"
}
writes_the_ears() {
cat >"$work/hears.py" <<'P'
import socket, sys
hears = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
hears.bind((sys.argv[1], int(sys.argv[2])))
hears.settimeout(float(sys.argv[3]))
try:
    print("heard", hears.recvfrom(9)[1][0])
except socket.timeout:
    print("nothing")
P
cat >"$work/calls.py" <<'P'
import socket, sys, time
calls = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
for _ in range(10):
    calls.sendto(b"x", (sys.argv[1], int(sys.argv[2])))
    time.sleep(0.2)
P
}
follows_the_road() {
  now=direct
  while sleep 0.2; do
    wanted=$(cat "$work/computers/road" 2>/dev/null || true)
    [ -n "$wanted" ] && [ "$wanted" != "$now" ] || continue
    case "$wanted" in
      relay) router_gives --random-fully ;;
      direct)
        router_gives
        iptables -F INPUT
        ;;
      away) ip -n casa link set eth0 down ;;
      second) plugs_into router router2 10.66.0 ;;
      first) plugs_into router2 router 10.77.0 ;;
      alone) iptables -I INPUT -d 10.88.0.1 -j DROP ;;
    esac
    now=$wanted
    echo "$now" >"$work/computers/road-now"
  done
}
