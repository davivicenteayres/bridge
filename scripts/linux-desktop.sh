#!/usr/bin/env bash
set -euo pipefail
whole=
[ "${GITHUB_ACTIONS:-}" = true ] && [ "$(uname -s)" = Linux ] || { echo "linux-desktop: cria uma pessoa, abre uma sessão gráfica e muda a rede, só corre no Linux do CI." >&2; exit 2; }
bin=$(cd "$1" && pwd)
here=$(cd "$(dirname "$0")" && pwd)
shots=$2
who=pessoa
mkdir -p "$shots"
work=$(mktemp -d "$RUNNER_TEMP/linux-desktop.XXXXXX")
chmod 755 "$work"
mkdir "$work/computers" "$work/caddy" "$work/log" "$work/desk"
chmod 755 "$bin"/*
fail() {
  echo "linux-desktop: $1" >&2
  tail -n 40 "$work"/log/*.log >&2 || true
  exit 1
}
ns() { sudo ip netns exec "$@"; }
finish() {
  sudo pkill -f "$bin/" || true
  [ -n "$whole" ] || [ -z "${session:-}" ] || picture at-the-fall || true
  [ -n "$whole" ] || sudo journalctl -b --no-pager _UID="$(id -u "$who" 2>/dev/null || echo 0)" | grep -iE 'bridge|polkit|keyring|gcr' | tail -n 40 >&2 || true
  rm -rf "${work:?}" || true
  [ -n "$whole" ] || exit 1
}
trap finish EXIT

echo "== a tela: um GNOME verdadeiro, com uma pessoa nova e sem sudo"
sudo apt-get update -q >/dev/null
sudo DEBIAN_FRONTEND=noninteractive apt-get install -qy --no-install-recommends gdm3 gnome-session ubuntu-session gnome-shell gnome-terminal gnome-keyring libpam-gnome-keyring policykit-1-gnome \
  xserver-xorg-core xserver-xorg-video-dummy xserver-xorg-input-libinput dbus-user-session libpam-systemd at-spi2-core gir1.2-atspi-2.0 python3-gi xdotool x11-utils x11-xkb-utils dconf-cli imagemagick locales >/dev/null 2>&1 || fail "o GNOME não se instalou"
sudo apt-get purge -qy byobu >/dev/null 2>&1 || fail "o Byobu da máquina do GitHub não saiu"
sudo locale-gen pt_BR.UTF-8 >/dev/null
echo 'LANG=pt_BR.UTF-8' | sudo tee /etc/default/locale >/dev/null
echo 'PATH="/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin:/usr/games:/usr/local/games:/snap/bin"' | sudo tee /etc/environment >/dev/null
(cd "$work" && apt-get download bash >/dev/null 2>&1 && dpkg -x bash_*.deb bash)
sudo useradd --create-home --skel "$work/bash/etc/skel" --shell /bin/bash "$who"
home=/home/$who
sudo mkdir -p /etc/X11/xorg.conf.d "$home/.config" "$home/Downloads" "$home/side-project"
sudo cp "$here/linux-desktop-screen.conf" /etc/X11/xorg.conf.d/10-dummy.conf
echo yes | sudo tee "$home/.config/gnome-initial-setup-done" >/dev/null
sudo cp "$bin/bridge-host-linux-x86_64.tar.gz" "$home/Downloads/"
sudo chown -R "$who:" "$home"
sudo mkdir -p /etc/dconf/profile /etc/dconf/db/local.d
printf 'user-db:user\nsystem-db:local\n' | sudo tee /etc/dconf/profile/user >/dev/null
printf "[org/gnome/desktop/input-sources]\nsources=[('xkb', 'us')]\n" | sudo tee /etc/dconf/db/local.d/00-keyboard >/dev/null
sudo dconf update
printf '[daemon]\nWaylandEnable=false\nAutomaticLoginEnable=true\nAutomaticLogin=%s\nDefaultSession=ubuntu-xorg.desktop\n' "$who" | sudo tee /etc/gdm3/custom.conf >/dev/null
if sudo -l -U "$who" | grep -q 'may run'; then fail "a pessoa da prova tem sudo"; fi

sessions() { loginctl list-sessions --no-legend | awk -v who="$who" '$3 == who {print $1}' | while read -r it; do [ "$(loginctl show-session "$it" -p Class --value)" != user ] || echo "$it"; done; }
as() { sudo -u "$who" env -i "${session[@]}" "$@"; }
enters() {
  local shell=
  sudo systemctl restart gdm3
  for _ in {1..90}; do
    [ -n "$(sessions)" ] && shell=$(pgrep -u "$who" -n -x gnome-shell) && break
    sleep 1
  done
  [ -n "$shell" ] || return 1
  sleep 10
  mapfile -d '' -t session < <(sudo cat "/proc/$(pgrep -u "$who" -n -x gnome-shell)/environ")
  as gsettings set org.gnome.desktop.interface toolkit-accessibility true
  as gsettings set org.gnome.desktop.session idle-delay 0
  as gsettings set org.gnome.desktop.input-sources sources "[('xkb', 'us')]"
  as setxkbmap us
  echo "linux-desktop: teclado $(as setxkbmap -query | xargs), $(as gsettings get org.gnome.desktop.input-sources sources)"
  as xdotool key Escape
  sleep 2
}
front() { as xprop -id "$(as xdotool getactivewindow 2>/dev/null)" WM_CLASS 2>/dev/null | tr '[:upper:]' '[:lower:]' || true; }
is_the_terminal() { [[ $(front) == *gnome-terminal* ]]; }
opens_the_terminal() {
  as xdotool key super
  sleep 2
  as xdotool type --delay 60 terminal
  sleep 2
  as xdotool key Return
  for _ in {1..60}; do
    if is_the_terminal; then sleep 2; return 0; fi
    sleep 0.5
  done
  return 1
}
cat >"$work/reads.py" <<'P'
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
def under(it):
    if it is None:
        return
    yield it
    for at in range(it.get_child_count()):
        yield from under(it.get_child_at_index(at))
for it in under(Atspi.get_desktop(0)):
    if it.get_role() == Atspi.Role.TERMINAL:
        print(Atspi.Text.get_text(it, 0, Atspi.Text.get_character_count(it)))
P
reads() { as python3 - <"$work/reads.py"; }
writes() {
  local wanted seen
  wanted=$(tr -d '[:space:]' <<<"$1")
  for _ in 1 2 3; do
    as xdotool type --delay 30 -- "$1"
    for _ in {1..10}; do
      seen=$(reads | tr -d '[:space:]')
      [[ $seen != *"$wanted" ]] || return 0
      sleep 0.2
    done
    echo "saiu outra coisa no lugar de '$1', a pessoa apaga e escreve de novo" >&2
    as xdotool key ctrl+u
    sleep 0.3
  done
  return 1
}
picture() { as import -window root png:- >"$shots/linux-$1.png"; }
service() {
  local all
  all=$(pgrep -u "$who" -x bridge-host || true)
  [ -n "$all" ] || { echo nobody; return 0; }
  [ "$(wc -l <<<"$all")" = 1 ] || { echo "FAILED há mais de um: $all"; return 0; }
  echo "$(ps -o pid=,lstart= -p "$all" | xargs) $(loginctl show-user "$who" -p Linger)"
}
does() {
  local what=${1%% *} rest=${1#* }
  if pgrep -u "$who" gcr-prompter >/dev/null; then
    picture prompt
    echo "FAILED apareceu um pedido do porta-chaves"
    return 0
  fi
  case "$what" in
    terminal) opens_the_terminal || { picture no-terminal; echo "FAILED o Terminal não abriu, à frente está $(front)"; } ;;
    types)
      is_the_terminal || { picture not-in-front; echo "FAILED à frente está $(front)"; return 0; }
      writes "$rest" || { picture not-typed; echo "FAILED três vezes saiu outra coisa: $(reads | tail -n 4)"; return 0; }
      as xdotool key Return
      ;;
    gives-up) as xdotool key ctrl+c ;;
    reads) reads ;;
    picture) picture "$rest" ;;
    agent) sudo -u "$who" env HOME="$home" "$home/.local/bin/claude" agents --json --all | jq -r --arg name "$rest" '.[] | select(.name == $name) | .sessionId' ;;
    service) service ;;
    closes | closes-halfway)
      as xdotool key alt+F4
      if [ "$what" = closes-halfway ]; then sleep 2; picture 4-closes-halfway; as xdotool key Return; fi
      for _ in {1..40}; do pgrep -u "$who" -x bash >/dev/null || return 0; sleep 0.5; done
      picture still-open
      echo "FAILED o Terminal não fechou"
      ;;
    leaves)
      as gnome-session-quit --logout --no-prompt
      for _ in {1..90}; do [ -n "$(sessions)" ] || return 0; sleep 1; done
      echo "FAILED a sessão não acabou"
      ;;
    enters) enters || echo "FAILED a sessão não abriu" ;;
    stays-no-more) sudo loginctl disable-linger "$who" ;;
    *) echo "FAILED não sei fazer: $1" ;;
  esac
}

echo "== a rede: o computador com tela está na rua, e o outro atrás de um roteador"
sudo ip link add name street type bridge
sudo ip addr add 10.88.0.1/24 dev street
sudo ip link set street up
for one in router casa; do
  sudo ip netns add "$one"
  ns "$one" ip link set lo up
done
sudo ip link add s-router type veth peer name wan netns router
sudo ip link set s-router master street
sudo ip link set s-router up
ns router ip addr add 10.88.0.2/24 dev wan
ns router ip link set wan up
ns router ip route add default via 10.88.0.1
ns router sysctl -qw net.ipv4.ip_forward=1
ns router iptables -t nat -A POSTROUTING -o wan -j MASQUERADE
ns router iptables -P FORWARD DROP
ns router iptables -A FORWARD -i lan -o wan -j ACCEPT
ns router iptables -A FORWARD -i wan -o lan -m conntrack --ctstate ESTABLISHED,RELATED -j ACCEPT
sudo ip link add lan netns router type veth peer name eth0 netns casa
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
for _ in {1..50}; do
  [ "$(ns casa curl -s --max-time 5 --cacert "$root" -o /dev/null -w '%{http_code}' "$origin/go/x" || true)" != 400 ] || break
  sleep 0.2
done
sudo cp "$root" /usr/local/share/ca-certificates/linux-desktop.crt
sudo update-ca-certificates >/dev/null 2>&1
[ "$(curl -s --max-time 5 -o /dev/null -w '%{http_code}' "$origin/go/x")" = 400 ] || fail "o computador com tela não chega ao servidor"

enters || fail "a sessão gráfica não abriu"
first=$(sessions | head -1)
echo "linux-desktop: sessão $(loginctl show-session "$first" -p Type -p Class -p Seat -p Service | tr '\n' ' ')"
sudo -u "$who" mkdir -p "$home/.local/bin"
sudo install -m 755 "$bin/fake-claude" /opt/fake-claude
printf '#!/bin/sh\nKB_FAKE_CLAUDE_HOME="$HOME" exec /opt/fake-claude "$@"\n' | sudo -u "$who" tee "$home/.local/bin/claude" >/dev/null
sudo -u "$who" chmod 755 "$home/.local/bin/claude"
sudo -u "$who" env HOME="$home" sh -c 'cd ~/side-project && printf "\n\n" | ~/.local/bin/claude --settings "{}"' >/dev/null
picture 0-desktop
(
  while sleep 0.1; do
    [ -f "$work/desk/wish" ] || continue
    wish=$(cat "$work/desk/wish")
    rm "$work/desk/wish"
    does "$wish" >"$work/desk/granted.part" 2>>"$work/log/desk.log" || echo "FAILED saiu mal: $wish" >"$work/desk/granted.part"
    mv "$work/desk/granted.part" "$work/desk/granted"
  done
) &
ns casa setpriv --reuid "$(id -u)" --regid "$(id -g)" --init-groups env HOME="$HOME" PATH="$PATH" \
  KB_DESK="$work/desk" KB_REAL_HOST="$bin/bridge-host" KB_FAKE_CLAUDE="$bin/fake-claude" KB_TWO_ROOT="$root" KB_TWO_FOLDER="$work/computers" \
  "$bin/host-tests" --ignored --nocapture --exact keyring::tests::desktop::a_person_joins_by_the_terminal_of_a_desktop_and_it_stays_after_they_leave 2>&1 | tee "$work/log/said.log" \
  || fail "a prova falhou"
grep -q "1 passed" "$work/log/said.log" || fail "a prova não correu"
echo "linux-desktop: num Ubuntu com GNOME (X11), uma pessoa sem sudo junta-se pelo Terminal, e a Bridge continua a mesma depois de fechar o Terminal e de sair da sessão. Imitados: o Claude, a conta, o servidor, o roteador e a internet. Por provar: Wayland, e ligar o computador de novo."
whole=yes
