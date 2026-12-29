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
if [ -n "$id" ]; then
  timeout 60 script -qec "claude --resume $id --bg -- SEGUNDA-MENSAGEM" /dev/null < <(sleep 40) | sed 's/\x1b\[[0-9;?]*[a-zA-Z]//g' | tail -20
  sleep 10
  timeout 30 claude agents --json < /dev/null
  timeout 30 claude logs "${id:0:8}" < /dev/null | sed 's/\x1b\[[0-9;?]*[a-zA-Z]//g' | tail -30
  timeout 30 claude stop "${id:0:8}" < /dev/null; echo "parar: saída $?"
fi
echo "== o que o servidor de mentira viu"
cat "$HOME/mentira.log"
