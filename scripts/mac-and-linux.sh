#!/usr/bin/env bash
set -euo pipefail
whole=
[ "${GITHUB_ACTIONS:-}" = true ] && [ "$(uname -s)" = Darwin ] || { echo "mac-and-linux: muda a rede do Mac e confia num certificado de teste, só corre no CI." >&2; exit 2; }
mac=$(cd "$1" && pwd)
linux=$(cd "$2" && pwd)
breaks=${3:-}
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d "$RUNNER_TEMP/mac-and-linux.XXXXXX")
place=/opt/kb-mac
cd "$work"
line=""
stop() {
  [ -z "$line" ] || kill "$line" 2>/dev/null || true
  [ ! -s qemu.pid ] || sudo kill "$(sudo cat qemu.pid)" 2>/dev/null || true
  sudo pfctl -q -d 2>/dev/null || true
}
trap 'mkdir -p "$GITHUB_WORKSPACE/watch"; cp -R "$place/watch/." mac-watch.txt "$GITHUB_WORKSPACE/watch/" || true; stop; [ -n "$whole" ] || exit 1' EXIT
fail() {
  echo "mac-and-linux: $1" >&2
  tail -n 12 serial.log qemu.log sshd.log trust.log >&2 || true
  exit 1
}
step() { echo "== Mac e Linux, aos ${SECONDS}s: $1"; }

step "a pasta da prova, longe das pastas das pessoas"
sudo install -d -o "$(id -un)" "$place"
mkdir -p "$place/bin" "$place/home" "$place/linux"
cp "$mac/bridge-host" "$mac/fake-claude" "$place/bin/"
cp "$linux"/* "$here"/{mac-and-linux-inside.sh,on-the-mac.sh,two-houses-net.sh,two-houses.caddy} "$place/linux/"
id -un >"$place/linux/mac-user"

step "um Linux inteiro, numa máquina imitada"
HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_INSTALL_CLEANUP=1 brew install -q qemu >brew.log 2>&1 || { tail -n 20 brew.log >&2; exit 1; }
curl -fsSL --retry 3 -o linux.img https://cloud-images.ubuntu.com/releases/noble/release-20261213/ubuntu-24.04-server-cloudimg-arm64.img
echo "ea34206e23c020547e9545654f3ac9369bfd6e02b5d29e0686b143a14cbe73a7  linux.img" | shasum -a 256 -c - >/dev/null || fail "a imagem do Ubuntu não tem a soma esperada"
qemu-img resize -q linux.img 12G
ssh-keygen -q -t ed25519 -N '' -f key
ssh-keygen -q -t ed25519 -N '' -f "$place/linux/mac-key"
ssh-keygen -q -t ed25519 -N '' -f mac-host
mkdir seed
printf 'instance-id: kb\nlocal-hostname: linux-da-prova\n' >seed/meta-data
printf '#cloud-config\nssh_authorized_keys: ["%s"]\npackage_update: false\n' "$(cat key.pub)" >seed/user-data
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
sudo "$(command -v qemu-system-aarch64)" -M virt -accel tcg,thread=multi -cpu max,pauth-impdef=on -smp 3 -m 2048 \
  -bios "$(brew --prefix qemu)/share/qemu/edk2-aarch64-code.fd" -display none -daemonize -pidfile qemu.pid -serial file:serial.log \
  -drive if=virtio,format=qcow2,file=linux.img -drive if=virtio,format=raw,readonly=on,file=seed.iso \
  -netdev vmnet-host,id=mac,start-address=192.168.77.1,end-address=192.168.77.20,subnet-mask=255.255.255.0 -device virtio-net-pci,netdev=mac,mac=52:54:00:77:00:02 \
  -netdev user,id=out,hostfwd=tcp:127.0.0.1:2222-:22 -device virtio-net-pci,netdev=out,mac=52:54:00:77:00:03 \
  -fsdev "local,id=place,path=$place,security_model=none" -device virtio-9p-pci,fsdev=place,mount_tag=place 2>qemu.log || fail "o Linux não arrancou"

step "o Mac deixa o Linux mandar nele, só por dentro da máquina"
cat >sshd_config <<D
Port 2200
ListenAddress 127.0.0.1
HostKey $work/mac-host
AuthorizedKeysFile $place/linux/mac-key.pub
PasswordAuthentication no
KbdInteractiveAuthentication no
UsePAM no
StrictModes no
MaxSessions 200
PidFile none
D
/usr/sbin/sshd -D -e -f "$work/sshd_config" 2>sshd.log &
line=$!

in_linux() { ssh -q -i key -p 2222 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=5 -o ServerAliveInterval=15 ubuntu@127.0.0.1 "$@"; }
for _ in {1..160}; do in_linux true && break; sleep 3; done
in_linux true || fail "o Linux não abriu"
step "o Linux responde"
in_linux "sudo mkdir -p $place && sudo mount -t 9p -o trans=virtio,version=9p2000.L,msize=262144,cache=none place $place" || fail "o Linux não vê a pasta da prova"

step "o Mac também não deixa entrar quem ele não chamou"
card=$(ifconfig | awk '/^[a-z]/ {sub(":", "", $1); at = $1} /inet 192\.168\.77\.1 / {print at}')
[ -n "$card" ] || fail "o Mac não tem a rede da prova"
sudo route -q -n add -net 10.88.0.0/24 192.168.77.2
if [ "$breaks" = open ]; then
  sudo route -q -n add -net 10.77.0.0/24 192.168.77.2
else
  printf 'set skip on lo0\npass all keep state\nblock drop in quick on %s all\npass out quick on %s all keep state\n' "$card" "$card" >pf.conf
  sudo pfctl -q -E -f pf.conf 2>pf.log || { cat pf.log >&2; fail "o Mac não fechou a porta"; }
fi
echo "10.88.0.1 bridge.internal" | sudo tee -a /etc/hosts >/dev/null

(
  until [ -s "$place/root.crt" ]; do sleep 0.5; done
  sudo security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain "$place/root.crt" && echo yes >"$place/trusted"
) >trust.log 2>&1 &
(
  until [ -s "$place/watch/start" ]; do sleep 1; done
  for _ in {1..40}; do
    date +%s
    uptime
    sudo pfctl -s state 2>/dev/null | grep -i udp || true
    ps -Ao %cpu,comm -r | head -6
    sleep 5
  done
) >mac-watch.txt 2>&1 &
in_linux "sudo bash $place/linux/mac-and-linux-inside.sh $breaks" || fail "a prova falhou"
step "acabou"
whole=yes
