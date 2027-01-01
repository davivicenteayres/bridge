set -u
echo "kernel $(uname -r)"; id; . /etc/os-release; echo "$PRETTY_NAME"; nproc; free -m | sed -n 2p
ip -brief addr; ip route
for tool in ip nft iptables tc unshare curl python3 git; do printf '%s: ' "$tool"; command -v "$tool" || echo falta; done
for mod in CONFIG_NF_TABLES CONFIG_NFT_MASQ CONFIG_NF_NAT CONFIG_VETH CONFIG_NET_NS CONFIG_NET_SCH_NETEM CONFIG_IP_NF_TARGET_MASQUERADE; do zcat /proc/config.gz | grep -E "^$mod=" || echo "$mod falta"; done
gate=$(ip route | awk '/default/ {print $3}'); echo "windows em $gate"
(command -v iptables && command -v tc) >/dev/null || (apt-get update -qq && apt-get install -y -qq iptables iproute2 nftables) 2>&1 | tail -2
ip netns add casa && ip link add fora type veth peer name dentro netns casa
ip addr add 10.77.0.1/24 dev fora && ip link set fora up
ip -n casa addr add 10.77.0.2/24 dev dentro && ip -n casa link set dentro up && ip -n casa link set lo up && ip -n casa route add default via 10.77.0.1
sysctl -qw net.ipv4.ip_forward=1
iptables -t nat -A POSTROUTING -s 10.77.0.0/24 -o eth0 -j MASQUERADE && echo "nat posto"
iptables -P FORWARD ACCEPT
ip netns exec casa ping -c 2 -W 2 10.77.0.1 | tail -2
ip netns exec casa ping -c 2 -W 2 "$gate" | tail -2
ip netns exec casa ping -c 2 -W 2 1.1.1.1 | tail -2
ip netns exec casa tc qdisc add dev dentro root netem delay 40ms && echo "netem posto"
echo "=== programas do windows a partir daqui"
printf 'uma linha\n' | /mnt/c/Windows/System32/findstr.exe uma; echo "saiu $?"
ip netns exec casa /mnt/c/Windows/System32/cmd.exe /c ver; echo "do netns saiu $?"
export KB_X=olá WSLENV=KB_X; /mnt/c/Windows/System32/cmd.exe /c "echo %KB_X%"
echo "=== udp do netns para o windows e de volta"
cat >/mnt/c/Windows/Temp/udp.ps1 <<'P'
$socket = [Net.Sockets.UdpClient]::new(47000); $socket.Client.ReceiveTimeout = 15000
$from = [Net.IPEndPoint]::new([Net.IPAddress]::Any, 0)
try { $null = $socket.Receive([ref]$from); "recebi de $from"; $null = $socket.Send([byte[]](1,2), 2, $from) } catch { "nada chegou: $($_.Exception.InnerException.Message)" }
P
/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe -NoProfile -File 'C:\Windows\Temp\udp.ps1' & sleep 5
ip netns exec casa python3 - "$gate" <<'P'
import socket,sys
s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM); s.settimeout(1)
for i in range(6):
    s.sendto(b'x',(sys.argv[1],47000))
    try: print('resposta', s.recvfrom(9)); break
    except OSError as e: print('sem resposta', e)
P
wait
