#!/usr/bin/env bash
set -euo pipefail
bin=$(realpath "$1")
relay=$(realpath "$2")
work=$(mktemp -d)
cd "$work"
pids=()
trap 'kill "${pids[@]}" 2>/dev/null || true' EXIT
at() { local where=$1; shift; ip netns exec "$where" "$@"; }

for name in rede sala quarto outra mac win fora; do
  ip netns add $name
  at $name ip link set lo up
done
at rede ip link add br0 type bridge
at rede ip addr add 203.0.113.1/24 dev br0
at rede ip link set br0 up
cable() {
  ip link add "$2" netns "$1" type veth peer name "$4" netns "$3"
  at "$1" ip link set "$2" up
  at "$3" ip link set "$4" up
}
cable sala wan rede p1; at rede ip link set p1 master br0; at sala ip addr add 203.0.113.10/24 dev wan
cable outra wan rede p2; at rede ip link set p2 master br0; at outra ip addr add 203.0.113.20/24 dev wan
at sala ip link add lan type bridge; at sala ip addr add 192.168.50.1/24 dev lan; at sala ip link set lan up
cable mac wifi sala m1; at sala ip link set m1 master lan
at mac ip addr add 192.168.50.20/24 dev wifi; at mac ip route add default via 192.168.50.1
cable quarto wan sala m2; at sala ip link set m2 master lan
at quarto ip addr add 192.168.50.30/24 dev wan; at quarto ip route add default via 192.168.50.1
cable quarto lan win cabo; at quarto ip addr add 192.168.60.1/24 dev lan
at win ip addr add 192.168.60.4/24 dev cabo; at win ip route add default via 192.168.60.1
at outra ip link add lan type bridge; at outra ip addr add 10.9.0.1/24 dev lan; at outra ip link set lan up
cable fora wifi outra f1; at outra ip link set f1 master lan
at fora ip addr add 10.9.0.5/24 dev wifi; at fora ip route add default via 10.9.0.1
cable mac wifi2 outra f2; at outra ip link set f2 master lan
at mac ip link set wifi2 down

router() {
  local where=$1 mode=${2:-}
  at "$where" sysctl -qw net.ipv4.ip_forward=1
  at "$where" iptables -t nat -F
  at "$where" iptables -F
  at "$where" iptables -P FORWARD DROP
  at "$where" iptables -A FORWARD -i lan -j ACCEPT
  at "$where" iptables -A FORWARD -m conntrack --ctstate ESTABLISHED,RELATED -j ACCEPT
  at "$where" iptables -A INPUT -i wan -m conntrack --ctstate NEW -j DROP
  at "$where" iptables -t nat -A POSTROUTING -o wan -j MASQUERADE $mode
}
for name in sala quarto outra; do router $name; done

openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 2 -subj /CN=raiz-de-teste -keyout raiz.key -out raiz.pem 2>/dev/null
openssl req -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -subj /CN=passagem -keyout passagem.key -out passagem.csr 2>/dev/null
printf 'subjectAltName=IP:203.0.113.1\nbasicConstraints=CA:FALSE\n' > ext
openssl x509 -req -in passagem.csr -CA raiz.pem -CAkey raiz.key -CAcreateserial -days 2 -extfile ext -out passagem.pem 2>/dev/null
cat > relay.toml <<TOML
enable_relay = true
enable_quic_addr_discovery = true
enable_metrics = false
http_bind_addr = "203.0.113.1:80"
[tls]
https_bind_addr = "203.0.113.1:443"
cert_mode = "Manual"
manual_cert_path = "$work/passagem.pem"
manual_key_path = "$work/passagem.key"
TOML
at rede "$relay" --config-path relay.toml > relay.log 2>&1 &
pids+=($!)
sleep 3
kill -0 "${pids[0]}" || { echo "o servidor de passagem não abriu:"; cat relay.log; exit 1; }

common=(--relay https://203.0.113.1 --raiz raiz.pem)
"$bin" chave --key mac.bin > lista
"$bin" chave --key fora.bin >> lista
at win "$bin" atende "${common[@]}" --cifra so-pq --lista lista --saida win.json --segundos 1100 > atende.log 2>&1 &
pids+=($!)
for _ in $(seq 1 30); do [ -s win.json ] && break; sleep 1; done
[ -s win.json ] || { cat atende.log relay.log; exit 1; }

failed=0
run() {
  echo
  echo "== $1"
  local where=$2
  shift 2
  at "$where" "$bin" "$@" || { echo "FALHOU (saída $?)"; failed=1; }
}
echo "== o quarto barra quem vem da sala"
at mac ping -c1 -W2 192.168.60.4 >/dev/null 2>&1 && { echo "a sala alcança o quarto: a simulação está errada"; exit 1; } || echo "sim: ping sem resposta"
run "mesma casa, dois roteadores: da sala pro quarto (só ML-KEM, passagem nossa)" mac liga "${common[@]}" --outro win.json --key mac.bin --cifra so-pq
run "de outra casa pro quarto, atrás de dois roteadores (só ML-KEM)" fora liga "${common[@]}" --outro win.json --key fora.bin --cifra so-pq
run "só pela passagem nossa (só ML-KEM)" fora liga "${common[@]}" --outro win.json --key fora.bin --cifra so-pq --caminho passagem
run "sem ML-KEM: o outro lado só aceita ML-KEM" mac recusa "${common[@]}" --outro win.json --key mac.bin --cifra classica --exige-pq nao --codigo 42
run "identidade fora da lista" mac recusa "${common[@]}" --outro win.json --cifra so-pq --codigo 41

echo
echo "== troca de rede no meio: da sala pra outra casa aos 15 s, e de volta aos 35 s"
at mac "$bin" vigia "${common[@]}" --outro win.json --key mac.bin --cifra so-pq --segundos 60 &
watcher=$!
sleep 15
at mac ip link set wifi down
at mac ip link set wifi2 up
at mac ip addr add 10.9.0.9/24 dev wifi2
at mac ip route replace default via 10.9.0.1
echo "-- trocou pra outra casa"
sleep 20
at mac ip link set wifi2 down
at mac ip link set wifi up
at mac ip route replace default via 192.168.50.1
echo "-- voltou pra sala"
wait $watcher || { echo "FALHOU a troca de rede"; failed=1; }

echo
echo "== sem rede por 60 s: a ligação cai, religa e lê o grupo outra vez"
at mac "$bin" vigia "${common[@]}" --outro win.json --key mac.bin --cifra so-pq --segundos 100 &
watcher=$!
sleep 10
at mac ip link set wifi down
echo "-- sem rede"
sleep 60
at mac ip link set wifi up
at mac ip route replace default via 192.168.50.1
echo "-- com rede"
wait $watcher || { echo "FALHOU a religação"; failed=1; }

for name in sala outra; do
  router $name --random-fully
  at $name conntrack -F 2>/dev/null || true
done
echo "(espero 45 s: o quarto refaz a ligação ao servidor depois de mexer no roteador)"
sleep 45
run "roteadores que trocam a porta a cada destino" fora liga "${common[@]}" --outro win.json --key fora.bin --cifra so-pq

relay_pid=$(ip netns pids rede | while read -r one; do [ "$(cat /proc/$one/comm)" = iroh-relay ] && echo "$one"; done | head -1)
usage() { echo "servidor de passagem, $1: $(grep VmRSS /proc/$relay_pid/status | tr -s '\t ' ' '); CPU usada: $(awk '{printf "%.2f s", ($14+$15)/100}' /proc/$relay_pid/stat)"; }
echo
usage "antes de 1000 MB"
for _ in $(seq 1 20); do at fora "$bin" liga "${common[@]}" --outro win.json --key fora.bin --cifra so-pq --caminho passagem --voltas 1 | grep -c '^50 de 50 MB' >> passaram; done
echo "envios inteiros: $(grep -c 1 passaram) de 20"
usage "depois de 1000 MB"
for n in $(seq 1 50); do at fora "$bin" atende "${common[@]}" --cifra so-pq --saida "muitos-$n.json" --segundos 45 > /dev/null 2>&1 & done
sleep 30
usage "com mais 50 computadores ligados, parados"
echo
echo "== o que o quarto viu"
cat atende.log
echo "== passagem"
tail -5 relay.log
exit $failed
