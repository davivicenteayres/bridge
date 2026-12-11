#!/usr/bin/env bash
# Runs the agents command of BridgeCore (the one `kb-agents` sends over `ssh win`) in a Linux container,
# with fake `claude` processes, a fake `rex` and the state files `pc-agents` writes. Needs Docker.
#   scripts/check-agents-script.sh [PATH-TO-pc-agents]   with pc-agents, also prints `pc-agents list` to compare
set -euo pipefail
cd "$(dirname "$0")/.."
swift build --product kb-agents >/dev/null
CMD=$(.build/debug/kb-agents --script)
PCA=${1:-}
mounts=()
[ -n "$PCA" ] && mounts=(-v "$(cd "$(dirname "$PCA")" && pwd)/$(basename "$PCA"):/pc-agents:ro")

docker run --rm -i "${mounts[@]}" -e CMD="$CMD" ubuntu:24.04 bash -s <<'EOF'
set -e
apt-get update -qq >/dev/null && apt-get install -y -qq jq procps bsdextrautils >/dev/null 2>&1
useradd -m dev
cp /bin/sleep /usr/local/bin/claude
cat > /usr/local/bin/rex <<'REX'
#!/bin/bash
case "$1 $2 $3" in
  "block inspect block:aaa") echo '{"session_id":"session:S1","block":{"block_id":"block:aaa","label":"shell","window_id":"window:W1"}}' ;;
  "block inspect block:bbb") echo '{"session_id":"session:S1","block":{"block_id":"block:bbb","label":"shell","window_id":"window:W2"}}' ;;
  "block inspect block:ccc") echo '{"session_id":"session:S2","block":{"block_id":"block:ccc","label":"shell","window_id":"window:W3"}}' ;;
  "session inspect session:S1") echo '{"session_id":"session:S1","label":"kiwinotes","windows":[{"window_id":"window:W1","label":"b1","layers":[{"block_id":"block:aaa","label":"shell","window_id":"window:W1"}]},{"window_id":"window:W2","label":"rev"}]}' ;;
  "session inspect session:S2") echo '{"session_id":"session:S2","label":"web-server","windows":[{"window_id":"window:W3","label":"b2"}]}' ;;
  *) exit 1 ;;
esac
REX
chmod +x /usr/local/bin/rex
su dev -s /bin/bash <<'USER'
set -e
S=~/.local/state/pc-agents/blocks; mkdir -p $S ~/code/kiwinotes ~/code/work/web-server ~/other
rec() { echo "{\"block\":\"$1\",\"session_id\":\"$2\",\"cwd\":\"$3\",\"source\":\"$4\",\"args\":\"$5\",\"ts\":\"2026-12-11T19:14:27-03:00\"}" > "$S/$(printf %s "$1" | tr -c 'A-Za-z0-9._-' _).json"; }
rec block:aaa sess-a /home/dev/code/kiwinotes startup b1
rec block:bbb sess-b /home/dev/code/kiwinotes resume "rev"
rec block:ccc sess-c /home/dev/code/work/web-server startup b2
(cd ~/code/kiwinotes && REX_BLOCK=block:aaa CCD_ARGS=b1 nohup claude 1000 >/dev/null 2>&1 &)
(cd ~/code/kiwinotes && REX_BLOCK=block:bbb CCD_ARGS="rev --model opus" nohup claude 1000 >/dev/null 2>&1 &)
(cd ~/code/work/web-server && REX_BLOCK=block:ccc nohup claude 1000 >/dev/null 2>&1 &)
(cd ~/other && nohup claude 1000 >/dev/null 2>&1 &)                         # no REX_BLOCK: not an agent
(cd ~/other && REX_BLOCK=block:zzz nohup claude 1000 >/dev/null 2>&1 &)     # no hook record: not an agent
(cd ~/other && REX_BLOCK=block:aaa nohup sleep 1000 >/dev/null 2>&1 &)      # not claude
sleep 2
echo "--- BridgeCore agents command"
bash -c "$CMD"
if [ -f /pc-agents ]; then echo "--- pc-agents list"; bash /pc-agents list; fi
USER
EOF
