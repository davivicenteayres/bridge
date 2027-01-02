#!/usr/bin/env bash
set -euo pipefail
whole=
[ "$(hostname)" = linux-da-prova ] && [ "$(id -u)" = 0 ] && [ -d /opt/kb-mac/linux ] || { echo "mac-and-linux-inside: muda a rede, só corre no Linux que a mac-and-linux abre." >&2; exit 2; }
breaks=${1:-}
mac=/opt/kb-mac
work=/opt/kb-two
origin=https://bridge.internal:8443
step() { echo "== Mac e Linux: $1"; }
fail() {
  echo "mac-and-linux: $1" >&2
  tail -n 60 "$work"/log/*.log >&2 || true
  exit 1
}
stop() {
  pkill -f "$work/bin/" || true
  ssh -q -S /run/kb-mac/line -O exit mac 2>/dev/null || true
  for job in $(jobs -p); do kill "$job" 2>/dev/null || true; done
}
trap 'stop; [ -n "$whole" ] || exit 1' EXIT
mkdir -p "$work/bin" "$work/log" "$work/caddy" "$work/computers"
cp /opt/kb-mac/linux/* "$work/bin/"
chmod 755 "$work" "$work/computers" "$work/bin" "$work/bin/"*
source "$work/bin/two-houses-net.sh"
dpkg -i "$work"/bin/*.deb >/dev/null || fail "o conntrack não se instalou"
useradd --create-home --uid "$(stat -c %u "$mac/home")" kb
chown kb:kb "$work/computers"

step "a casa do Linux fica atrás de um roteador imitado, e só o Mac e a internet de mentira lhe ficam à frente"
builds_the_houses
iptables -A FORWARD -o out0 -j DROP
iptables -N between
iptables -I FORWARD -p udp -s 192.168.77.1 -j between
iptables -I FORWARD -p udp -d 192.168.77.1 -j between
iptables -A between -j RETURN
if [ "$breaks" = open ]; then
  in_router iptables -P FORWARD ACCEPT
  ip route add 10.77.0.0/24 via 10.88.0.2
fi

step "mandar no Mac, por fora das duas redes"
install -d -o kb -g kb -m 700 /run/kb-mac
install -o kb -g kb -m 600 /opt/kb-mac/linux/mac-key /run/kb-mac/key
runs_here=(setpriv --reuid kb --regid kb --init-groups env HOME=/home/kb)
"${runs_here[@]}" ssh -q -f -N -M -S /run/kb-mac/line -i /run/kb-mac/key -p 2200 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null "$(cat /opt/kb-mac/linux/mac-user)@10.0.2.2" </dev/null >/dev/null 2>&1 || fail "o Linux não manda no Mac"
on_mac() { "${runs_here[@]}" "$work/bin/on-the-mac.sh" "$mac/home" 0 "$@"; }
[ "$(on_mac uname -s)" = Darwin ] || fail "quem responde não é um Mac"

step "o servidor imitado e o relé aberto"
echo "10.88.0.1 bridge.internal" >>/etc/hosts
export GITHUB_ACTIONS=true
opens_the_server
install -m 644 "$root" "$mac/root.part"
mv "$mac/root.part" "$mac/root.crt"
for _ in {1..120}; do
  [ -s "$mac/trusted" ] && break
  sleep 0.5
done
[ "$(cat "$mac/trusted" 2>/dev/null)" = yes ] || fail "o Mac não aceitou o certificado de teste"

step "os dois chegam à internet de mentira, e nenhum chega à casa do outro"
writes_the_ears
cp "$work/hears.py" "$work/calls.py" "$mac/"
asks=(curl -s --max-time 20 --cacert "$mac/root.crt" -o /dev/null -w '%{http_code}' "$origin/go/x")
code=$(in_casa "${asks[@]}" || true)
[ "$code" = 400 ] || fail "o Linux não chega ao servidor: $code"
code=$(on_mac "${asks[@]}" || true)
[ "$code" = 400 ] || fail "o Mac não chega ao servidor: $code"
mac_hears() { on_mac python3 "$mac/hears.py" 0.0.0.0 "$1" 9; }
mac_calls() { on_mac python3 "$mac/calls.py" "$1" "$2" 2>/dev/null || true; }
mac_hears 47000 >"$work/log/mac-heard.log" &
ear=$!
sleep 3
in_casa python3 "$work/calls.py" 192.168.77.1 47000
wait "$ear"
grep -q nothing "$work/log/mac-heard.log" || fail "o Linux chega ao Mac sem ninguém o chamar"
for at in "10.77.0.2 casa" "10.88.0.2 router"; do
  ip netns exec "${at#* }" python3 "$work/hears.py" 0.0.0.0 47001 9 >"$work/log/linux-heard.log" &
  ear=$!
  sleep 1
  mac_calls "${at% *}" 47001
  wait "$ear"
  grep -q nothing "$work/log/linux-heard.log" || fail "o Mac chega a ${at% *} sem ninguém o chamar"
done
python3 "$work/hears.py" 10.88.0.1 47002 9 >"$work/log/internet-heard.log" &
ear=$!
sleep 1
in_casa python3 "$work/calls.py" 10.88.0.1 47002
wait "$ear"
grep -q "heard 10.88.0.2" "$work/log/internet-heard.log" || fail "a internet devia ver o endereço do roteador: $(cat "$work/log/internet-heard.log")"
python3 "$work/hears.py" 10.88.0.1 47003 9 >"$work/log/internet-heard-mac.log" &
ear=$!
sleep 1
mac_calls 10.88.0.1 47003
wait "$ear"
grep -q "heard 192.168.77.1" "$work/log/internet-heard-mac.log" || fail "a internet devia ouvir o Mac: $(cat "$work/log/internet-heard-mac.log")"
mac_hears 47000 >"$work/log/mac-hears-itself.log" &
ear=$!
sleep 3
mac_calls 127.0.0.1 47000
wait "$ear"
grep -q "heard 127.0.0.1" "$work/log/mac-hears-itself.log" || fail "o ouvido do Mac não ouve: $(cat "$work/log/mac-hears-itself.log")"

mkdir -p "$mac/watch"
chmod 777 "$mac/watch"
timeout 420 tcpdump -i mac0 -nn -tt -l "udp or tcp port 8443" >"$mac/watch/mac0.txt" 2>"$mac/watch/mac0.err" &
timeout 420 ip netns exec router tcpdump -i lan -nn -tt -l "udp or tcp port 8443" >"$mac/watch/lan.txt" 2>"$mac/watch/lan.err" &
timeout 220 ip netns exec router conntrack -E -p udp -o timestamp >"$mac/watch/conntrack.txt" 2>&1 &
(for _ in {1..40}; do date +%s; cat /proc/loadavg; head -1 /proc/stat; sleep 5; done) >"$mac/watch/load-linux.txt" 2>&1 &
date +%s.%N >"$mac/watch/start"
step "a prova"
follows_the_road &
counts_the_direct_road() {
  while sleep 0.1; do
    iptables -nvxL between | awk 'NR == 3 {print $2}' >"$work/computers/direct.next"
    mv "$work/computers/direct.next" "$work/computers/direct"
  done
}
counts_the_direct_road &
until [ -s "$work/computers/direct" ]; do sleep 0.1; done
if [ "$breaks" = relay ]; then
  (until [ "$(cat "$work/computers/road-now" 2>/dev/null)" = relay ]; do sleep 0.1; done; pkill -f "$work/bin/open_relay"; echo "== o relé foi desligado de propósito") &
fi
env=(HOME=/home/kb GITHUB_ACTIONS=true KB_REAL_HOST="$work/bin/bridge-host" KB_FAKE_CLAUDE="$work/bin/fake-claude" KB_TWO_ROOT="$mac/root.crt" KB_TWO_FOLDER="$work/computers" KB_TWO_MAC="$mac" KB_TWO_MAC_OPENER="$work/bin/on-the-mac.sh" KB_TWO_RELAYED="$work/computers/relayed" KB_TWO_DIRECT="$work/computers/direct")
in_casa setpriv --reuid kb --regid kb --init-groups env "${env[@]}" timeout -k 10 2100 "$work/bin/host-tests" --ignored --nocapture --exact \
  keyring::tests::two_houses::a_mac_and_a_linux_in_two_houses_join_and_use_each_other_until_one_forgets 2>&1 | tee "$work/log/said.log" \
  || fail "a prova falhou"
grep -q "1 passed" "$work/log/said.log" || fail "a prova não correu"
step "um Mac e um Linux verdadeiros, em duas redes, juntam-se, usam-se e esquecem-se. Imitados: o Claude, a conta, o roteador e a internet; os dois estão na mesma máquina."
whole=yes
