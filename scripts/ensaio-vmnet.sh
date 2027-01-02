#!/usr/bin/env bash
set -euo pipefail
whole=
[ "${GITHUB_ACTIONS:-}" = true ] && [ "$(uname -s)" = Darwin ] || { echo "ensaio-vmnet: muda a rede do Mac, só corre no CI." >&2; exit 2; }
work=$(mktemp -d "$RUNNER_TEMP/vmnet.XXXXXX")
cd "$work"
stop() {
  echo "== fim"; tail -n 30 serial.log qemu.log 2>/dev/null || true
  [ ! -s qemu.pid ] || sudo kill "$(sudo cat qemu.pid)" 2>/dev/null || true
}
trap 'stop; [ -n "$whole" ] || exit 1' EXIT
say() { echo "== ${SECONDS}s: $1"; }
say "a máquina"
sw_vers; sysctl -n hw.ncpu hw.memsize machdep.cpu.brand_string kern.hv_support || true
HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_INSTALL_CLEANUP=1 brew install -q qemu >brew.log 2>&1 || { tail -20 brew.log; exit 1; }
say "qemu instalado: $(qemu-system-aarch64 --version | head -1)"
qemu-system-aarch64 -M virt -netdev help 2>&1 | tr '\n' ' ' || true; echo
curl -fsSL --retry 3 -o linux.img https://cloud-images.ubuntu.com/releases/noble/release-20261213/ubuntu-24.04-server-cloudimg-arm64.img
echo "ea34206e23c020547e9545654f3ac9369bfd6e02b5d29e0686b143a14cbe73a7  linux.img" | shasum -a 256 -c
qemu-img resize -q linux.img 12G
ssh-keygen -q -t ed25519 -N '' -f key
mkdir seed
cat >seed/meta-data <<'D'
instance-id: kb
local-hostname: linux-da-prova
D
cat >seed/user-data <<D
#cloud-config
ssh_authorized_keys: ["$(cat key.pub)"]
package_update: false
D
cat >seed/network-config <<'D'
version: 2
ethernets:
  mac:
    match: {macaddress: "52:54:00:77:00:02"}
    set-name: mac0
    addresses: [192.168.77.2/24]
  out:
    match: {macaddress: "52:54:00:77:00:03"}
    set-name: out0
    dhcp4: true
D
hdiutil makehybrid -quiet -iso -joliet -default-volume-name cidata -o seed.iso seed
firmware=$(brew --prefix qemu)/share/qemu/edk2-aarch64-code.fd
start() {
  sudo "$(command -v qemu-system-aarch64)" -M virt "$@" -smp 3 -m 2048 -bios "$firmware" -display none -daemonize -pidfile qemu.pid -serial file:serial.log \
    -drive if=virtio,format=qcow2,file=linux.img -drive if=virtio,format=raw,readonly=on,file=seed.iso \
    -netdev vmnet-host,id=mac,start-address=192.168.77.1,end-address=192.168.77.20,subnet-mask=255.255.255.0 -device virtio-net-pci,netdev=mac,mac=52:54:00:77:00:02 \
    -netdev user,id=out,hostfwd=tcp:127.0.0.1:2222-:22 -device virtio-net-pci,netdev=out,mac=52:54:00:77:00:03 2>qemu.log
}
if start -accel hvf -cpu host; then say "arrancou com aceleração"; else
  cat qemu.log; start -accel tcg,thread=multi -cpu max,pauth-impdef=on || { cat qemu.log; exit 1; }
  say "arrancou sem aceleração"
fi
in_linux() { ssh -q -i key -p 2222 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=5 ubuntu@127.0.0.1 "$@"; }
for _ in {1..120}; do in_linux true && break; sleep 3; done
in_linux true || { say "o Linux não abriu"; exit 1; }
say "o Linux responde"
ifconfig | grep -B4 192.168.77 || { say "o Mac não tem o endereço 192.168.77.1"; ifconfig; exit 1; }
in_linux 'ip -br addr; nproc; uname -r'
ping -c 5 192.168.77.2
in_linux ping -c 3 192.168.77.1
sudo route -n add -net 10.88.0.0/24 192.168.77.2
say "as ferramentas"
in_linux 'command -v iptables nft conntrack python3 git openssl; true'
in_linux 'mkdir -p /tmp/d && cd /tmp/d && for it in pool/main/c/conntrack-tools/conntrack_1.4.8-1ubuntu1_arm64.deb; do curl -fsSLO http://ports.ubuntu.com/ubuntu-ports/$it || echo "não achei $it"; done; ls; sudo dpkg -i ./*.deb 2>&1 | tail -3; command -v conntrack || sudo apt-get install -y -qq conntrack 2>&1 | tail -2; command -v conntrack'
say "instaladas"
in_linux 'sudo bash -s' <<'L'
set -e
ip netns add router; ip netns add casa
ip link add street type veth peer name wan netns router
ip link add lan netns router type veth peer name eth0 netns casa
ip addr add 10.88.0.1/24 dev street; ip link set street up
ip -n router addr add 10.88.0.2/24 dev wan; ip -n router addr add 10.77.0.1/24 dev lan
ip -n casa addr add 10.77.0.2/24 dev eth0
for at in "router lo" "router wan" "router lan" "casa lo" "casa eth0"; do ip -n ${at% *} link set ${at#* } up; done
ip -n router route add default via 10.88.0.1; ip -n casa route add default via 10.77.0.1
sysctl -qw net.ipv4.ip_forward=1; iptables -P FORWARD ACCEPT
ip netns exec router sysctl -qw net.ipv4.ip_forward=1
ip netns exec router iptables -t nat -A POSTROUTING -o wan -j MASQUERADE
ip netns exec casa ping -c 3 192.168.77.1
L
ping -c 3 10.88.0.1; ping -c 3 10.88.0.2
if ping -c 2 -t 4 10.77.0.2; then say "o Mac chega à casa do Linux: MAL"; else say "o Mac não chega à casa do Linux"; fi
say "a porta com que o Linux chega ao Mac, e a resposta"
python3 - >heard.txt <<'P' &
import socket
s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM); s.bind(("192.168.77.1",47000)); s.settimeout(40)
d,a=s.recvfrom(9); print("ouvi",d,a); s.sendto(b"volta",a)
P
ear=$!
sleep 1
in_linux "sudo ip netns exec casa python3 -c 'import socket; s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM); s.bind((\"\",45555)); s.settimeout(20); s.sendto(b\"ida\",(\"192.168.77.1\",47000)); print(s.recvfrom(9))'"
wait "$ear"; cat heard.txt
say "a velocidade"
in_linux 'openssl speed -seconds 2 -evp aes-256-gcm 2>/dev/null | tail -1; openssl speed -seconds 2 ecdsap256 2>/dev/null | tail -1'
head -c 30000000 /dev/zero >zeros; time scp -q -i key -P 2222 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null zeros ubuntu@127.0.0.1:/tmp/zeros
say "a rede entre o Mac e o Linux deu"
whole=yes
