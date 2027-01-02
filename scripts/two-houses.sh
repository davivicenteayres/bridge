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
source "$work/bin/two-houses-net.sh"
useradd --create-home kb
chown kb:kb "$work/computers"
apt-get update -qq && apt-get install -y -qq conntrack iptables >/dev/null 2>&1 || fail "o iptables não se instalou"

step "a casa do Linux fica atrás de um roteador, e o Windows só chega à internet de mentira"
windows=$(ip route | awk '/^default/ {print $3}')
here=$(ip -4 -o addr show eth0 | awk '{sub("/.*", "", $4); print $4}')
builds_the_houses
"$system/route.exe" add 10.88.0.0 mask 255.255.255.0 "$here"

step "o servidor imitado e o relé aberto"
origin=https://bridge.internal:8443
echo "10.88.0.1 bridge.internal" >>/etc/hosts
printf '\r\n10.88.0.1 bridge.internal\r\n' >>"$system/drivers/etc/hosts"
export GITHUB_ACTIONS
opens_the_server
cp "$root" "$work/root.crt"
chmod 644 "$work/root.crt"
chmod 755 "$work/computers"
cp "$root" "$place/home/root.crt"
"$system/certutil.exe" -addstore -f Root 'C:\kb-two\home\root.crt' >/dev/null || fail "o Windows não aceitou o certificado de teste"

step "os dois chegam à internet de mentira, com o mesmo ouvido que a seguir não ouve nada, e nenhum chega à casa do outro"
code=$(in_casa curl -s --max-time 20 --cacert "$work/root.crt" -o /dev/null -w '%{http_code}' "$origin/go/x" || true)
[ "$code" = 400 ] || fail "o Linux não chega ao servidor: $code"
code=$("$system/curl.exe" -s --ssl-no-revoke -o NUL -w '%{http_code}' "$origin/go/x" || true)
[ "$code" = 400 ] || fail "o Windows não chega ao servidor: $code"
writes_the_ears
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
follows_the_road &
env=(WSLENV=GITHUB_ACTIONS KB_TWO_SHELL="/mnt/c/Program Files/PowerShell/7/pwsh.exe" HOME=/home/kb KB_REAL_HOST="$work/bin/bridge-host" KB_FAKE_CLAUDE="$work/bin/fake-claude" KB_TWO_ROOT="$work/root.crt" KB_TWO_FOLDER="$work/computers" KB_TWO_WINDOWS="$place" KB_TWO_WINDOWS_SEEN='C:\kb-two' KB_TWO_RELAYED="$work/computers/relayed")
for proof in by_hand::a_person_joins_a_windows_and_a_linux_by_the_buttons by_hand::a_nickname_changed_in_the_window_reaches_another_computer_that_controls two_houses::a_windows_and_a_linux_in_two_houses_join_and_use_each_other_until_one_forgets; do
  in_casa setpriv --reuid kb --regid kb --init-groups env "${env[@]}" timeout -k 10 1500 "$work/bin/host-tests" --ignored --nocapture --exact \
    "keyring::tests::$proof" | tee "$work/log/said.log" \
    || fail "a prova falhou: $proof"
  grep -q "1 passed" "$work/log/said.log" || fail "a prova não correu: $proof"
done
step "um Windows e um Linux verdadeiros, em duas redes, juntam-se, usam-se e esquecem-se."
