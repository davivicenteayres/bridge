#!/usr/bin/env bash
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
export PATH="$HOME/.local/bin:$PATH"
claude --version
mkdir -p "$HOME/projeto-teste" && cd "$HOME/projeto-teste"
echo "== sem login nenhum"
timeout 60 claude --bg --name sem-login --model haiku "PRIMEIRA-MENSAGEM" < /dev/null; echo "saída $?"
timeout 30 claude agents --json < /dev/null; echo "saída $?"
echo
echo "== com um servidor de mentira nesta máquina, sem credencial de ninguém"
python3 "$here/passagem-de-mentira.py" 2> "$HOME/mentira.log" &
fake=$!
trap 'kill $fake' EXIT
sleep 1
export ANTHROPIC_BASE_URL=http://127.0.0.1:8123 ANTHROPIC_API_KEY=chave-de-mentira CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1
timeout 60 claude -p --model haiku "PRIMEIRA-MENSAGEM" < /dev/null; echo "claude -p: saída $?"
echo "== confiar na pasta, pela tela do próprio Claude, num terminal invisível"
python3 "$here/confia.py"; echo "confiar: saída $?"
jq -c '.projects | map_values({hasTrustDialogAccepted})' "$HOME/.claude.json"
timeout 60 claude --bg --name com-mentira --model haiku "PRIMEIRA-MENSAGEM" < /dev/null; echo "claude --bg: saída $?"
sleep 10
timeout 30 claude agents --json < /dev/null | tee "$HOME/agentes.json"; echo "saída $?"
id=$(jq -r '[.[]? | select(.name == "com-mentira") | .sessionId][0] // empty' "$HOME/agentes.json")
echo "sessão: ${id:-nenhuma}"
clean() { sed 's/\x1b\[[0-9;?]*[a-zA-Z]//g'; }
try() {
  local name=$1 before=$2 agent
  echo
  echo "== mensagem a um agente já aberto: $name"
  timeout 60 claude --bg --name "$name" --model haiku "PRIMEIRA-MENSAGEM" < /dev/null > /dev/null
  sleep 10
  agent=$(timeout 30 claude agents --json < /dev/null | jq -r --arg name "$name" '[.[]? | select(.name == $name) | .sessionId][0] // empty')
  timeout 30 script -qec "$before claude --resume $agent --bg -- SEGUNDA-MENSAGEM" /dev/null < <(sleep 40) > "$HOME/$name.out"
  clean < "$HOME/$name.out" | grep -aoE 'Sent your prompt[^;]*|started a copy as [0-9a-f]+|No conversation[^.]*' | head -3
  sleep 5
  echo "agentes abertos agora: $(timeout 30 claude agents --json < /dev/null | jq length)"
  timeout 30 claude agents --json < /dev/null | jq -r '.[].id' | while read -r one; do timeout 30 claude stop "$one" < /dev/null > /dev/null; done
}
timeout 30 claude stop "${id:0:8}" < /dev/null; echo "parar: saída $?"
echo "CI=${CI:-} TERM=${TERM:-sem TERM}"
try com-bloqueio "stty rows 40 cols 200; TERM=xterm-256color"
unset CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC
try sem-bloqueio "stty rows 40 cols 200; TERM=xterm-256color"
sleep 20
try sem-bloqueio-de-novo "stty rows 40 cols 200; TERM=xterm-256color"
echo
echo "== parar o agente e retomar com a mensagem"
timeout 60 claude --bg --name parado --model haiku "PRIMEIRA-MENSAGEM" < /dev/null > /dev/null
sleep 10
agent=$(timeout 30 claude agents --json < /dev/null | jq -r '[.[]? | select(.name == "parado") | .sessionId][0] // empty')
timeout 30 claude stop "${agent:0:8}" < /dev/null
sleep 3
timeout 30 script -qec "stty rows 40 cols 200; TERM=xterm-256color claude --resume $agent --bg -- SEGUNDA-MENSAGEM" /dev/null < <(sleep 40) | clean | grep -aE 'backgrounded|copy|Sent|note' | head -4
sleep 10
echo "era ${agent:0:8}; abertos agora: $(timeout 30 claude agents --json < /dev/null | jq -c '[.[].id]')"
echo "== o que o servidor de mentira viu"
cat "$HOME/mentira.log"
