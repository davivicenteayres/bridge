#!/usr/bin/env bash
set -euo pipefail
[ "${GITHUB_ACTIONS:-}" = true ] && grep -qi microsoft /proc/version && [ "$(id -u)" = 0 ] || { echo "two-houses: muda a rede e confia num certificado de teste, só corre no Linux dentro do Windows do CI." >&2; exit 2; }
place=/mnt/c/kb-two
system=/mnt/c/Windows/System32
work=/opt/kb-two
step() { echo "== duas casas: $1"; }
fail() {
  echo "two-houses: $1" >&2
  tail -n 60 "$work"/log/*.log >&2 || true
  exit 1
}
mkdir -p "$work/bin" "$work/log" "$work/caddy" "$work/computers"
cp "$place/linux/"* "$work/bin/"
chmod 755 "$work" "$work/bin" "$work/bin/"*
useradd --create-home kb
chown kb:kb "$work/computers"
apt-get update -qq && apt-get install -y -qq conntrack iptables >/dev/null 2>&1 || fail "o iptables não se instalou"

step "a casa do Linux fica atrás de um roteador, e o Windows só chega à internet de mentira"
windows=$(ip route | awk '/^default/ {print $3}')
here=$(ip -4 -o addr show eth0 | awk '{sub("/.*", "", $4); print $4}')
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
in_router() { ip netns exec router "$@"; }
in_casa() { ip netns exec casa "$@"; }
in_router sysctl -qw net.ipv4.ip_forward=1
router_gives() {
  in_router iptables -t nat -F POSTROUTING
  in_router iptables -t nat -A POSTROUTING -o wan -j MASQUERADE "$@"
  in_router conntrack -F >/dev/null 2>&1
}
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
"$system/route.exe" add 10.88.0.0 mask 255.255.255.0 "$here"

step "o servidor imitado e o relé aberto"
origin=https://bridge.internal:8443
echo "10.88.0.1 bridge.internal" >>/etc/hosts
printf '\r\n10.88.0.1 bridge.internal\r\n' >>"$system/drivers/etc/hosts"
export GITHUB_ACTIONS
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
cp "$root" "$work/root.crt"
chmod 644 "$work/root.crt"
chmod 755 "$work/computers"
cp "$root" "$place/home/root.crt"
"$system/certutil.exe" -addstore -f Root 'C:\kb-two\home\root.crt' >/dev/null || fail "o Windows não aceitou o certificado de teste"
for _ in {1..50}; do [ -s "$work/computers/relayed" ] && break; sleep 0.2; done
[ -s "$work/computers/relayed" ] || fail "o relé não abriu"

step "os dois chegam à internet de mentira, com o mesmo ouvido que a seguir não ouve nada, e nenhum chega à casa do outro"
code=$(in_casa curl -s --max-time 20 --cacert "$work/root.crt" -o /dev/null -w '%{http_code}' "$origin/go/x" || true)
[ "$code" = 400 ] || fail "o Linux não chega ao servidor: $code"
code=$("$system/curl.exe" -s --ssl-no-revoke -o NUL -w '%{http_code}' "$origin/go/x" || true)
[ "$code" = 400 ] || fail "o Windows não chega ao servidor: $code"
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
shell="$system/WindowsPowerShell/v1.0/powershell.exe"
hears='$it = New-Object Net.Sockets.UdpClient 47000; $it.Client.ReceiveTimeout = 9000; $from = New-Object Net.IPEndPoint ([Net.IPAddress]::Any), 0; try { $null = $it.Receive([ref]$from); "heard $from" } catch { "nothing" }'
calls() { echo "\$it = New-Object Net.Sockets.UdpClient; 1..10 | ForEach-Object { try { \$null = \$it.Send([byte[]](1), 1, '$1', $2) } catch {}; Start-Sleep -Milliseconds 200 }"; }
"$shell" -NoProfile -Command "$hears" >"$work/log/windows-heard.log" &
ear=$!
sleep 4
in_casa python3 "$work/calls.py" "$windows" 47000
wait "$ear"
grep -q nothing "$work/log/windows-heard.log" || fail "o Linux chega ao Windows sem ninguém o chamar"
for at in "10.77.0.2 casa" "10.88.0.2 router"; do
  ip netns exec "${at#* }" python3 "$work/hears.py" 0.0.0.0 47001 8 >"$work/log/linux-heard.log" &
  ear=$!
  sleep 1
  "$shell" -NoProfile -Command "$(calls "${at% *}" 47001)"
  wait "$ear"
  grep -q nothing "$work/log/linux-heard.log" || fail "o Windows chega a ${at% *} sem ninguém o chamar"
done
python3 "$work/hears.py" 10.88.0.1 47002 8 >"$work/log/internet-heard.log" &
ear=$!
sleep 1
in_casa python3 "$work/calls.py" 10.88.0.1 47002
wait "$ear"
grep -q "heard 10.88.0.2" "$work/log/internet-heard.log" || fail "a internet devia ver o endereço do roteador: $(cat "$work/log/internet-heard.log")"
python3 "$work/hears.py" 10.88.0.1 47003 8 >"$work/log/internet-heard-windows.log" &
ear=$!
sleep 1
"$shell" -NoProfile -Command "$(calls 10.88.0.1 47003)"
wait "$ear"
grep -q "heard $windows" "$work/log/internet-heard-windows.log" || fail "a internet devia ouvir o Windows: $(cat "$work/log/internet-heard-windows.log")"
"$shell" -NoProfile -Command "$hears" >"$work/log/windows-hears-itself.log" &
ear=$!
sleep 4
"$shell" -NoProfile -Command "$(calls 127.0.0.1 47000)"
wait "$ear"
grep -q "heard 127.0.0.1" "$work/log/windows-hears-itself.log" || fail "o ouvido do Windows não ouve: $(cat "$work/log/windows-hears-itself.log")"

step "o programa do Windows corre como um usuário comum"
"$place/bin/person.exe" 'C:\kb-two\home' 0 'C:\Windows\System32\whoami.exe' /groups /fo csv >"$work/log/who.log"
grep -q 'S-1-16-8192' "$work/log/who.log" || fail "não é um usuário comum"
if grep -q 'S-1-5-32-544' "$work/log/who.log"; then fail "é administrador"; fi
"$place/bin/person.exe" 'C:\kb-two\home' 0 'C:\Windows\System32\whoami.exe'

hostname linux-so-terminal
step "a prova"
(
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
) &
env=(WSLENV=GITHUB_ACTIONS KB_TWO_SHELL="/mnt/c/Program Files/PowerShell/7/pwsh.exe" HOME=/home/kb KB_REAL_HOST="$work/bin/bridge-host" KB_FAKE_CLAUDE="$work/bin/fake-claude" KB_TWO_ROOT="$work/root.crt" KB_TWO_FOLDER="$work/computers" KB_TWO_WINDOWS="$place" KB_TWO_WINDOWS_SEEN='C:\kb-two' KB_TWO_RELAYED="$work/computers/relayed")
for proof in by_hand::a_person_joins_a_windows_and_a_linux_by_the_buttons by_hand::a_nickname_changed_in_the_window_reaches_another_computer_that_controls two_houses::a_windows_and_a_linux_in_two_houses_join_and_use_each_other_until_one_forgets; do
  in_casa setpriv --reuid kb --regid kb --init-groups env "${env[@]}" timeout -k 10 1500 "$work/bin/host-tests" --ignored --nocapture --exact \
    "keyring::tests::$proof" | tee "$work/log/said.log" \
    || fail "a prova falhou: $proof"
  grep -q "1 passed" "$work/log/said.log" || fail "a prova não correu: $proof"
done
step "um Windows e um Linux verdadeiros, em duas redes, juntam-se, usam-se e esquecem-se."
