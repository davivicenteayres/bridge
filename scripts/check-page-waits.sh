#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
smoke=${1:-scripts/smoke-tauri.ps1}
wait=${2:-scripts/page-wait.ps1}
params=${3:-scripts/smoke-tauri.ps1}
watch=${4:-tauri/core/src/window.rs}
slowest_load=10
failed=0
loops=$(awk -v file="$smoke" '
  {
    line = $0
    opens = gsub(/\{/, "{", line)
    closes = gsub(/\}/, "}", line)
    if (!inloop && $0 ~ /^[ \t]*(for|while)[ \t]*\(|^[ \t]*do[ \t]*\{/) { inloop = 1; depth = 0; seen = 0 }
    if (inloop) {
      if ($0 ~ /Read-Window|FindFirst\(|MainWindowHandle/) print file ":" NR ": " $0
      depth += opens - closes
      if (opens > 0) seen = 1
      if (seen && depth <= 0) inloop = 0
    }
  }
' "$smoke")
if [ -n "$loops" ]; then
  echo "um laço do smoke lê a janela: a espera da página é o Wait-Page, com o \$LoadSeconds (T8671)."
  echo "$loops"
  failed=1
fi
body=$(awk '/^function Wait-Page/ { inside = 1 } inside { print } inside && /^}/ { exit }' "$wait")
if [ -z "$body" ]; then
  echo "$wait não tem o function Wait-Page."
  failed=1
elif ! grep -q -- '-ge \$LoadSeconds' <<<"$body"; then
  echo "o Wait-Page de $wait devia parar no \$LoadSeconds, e não para."
  failed=1
elif grep -qE -- 'TotalSeconds -(lt|le|gt|ge) [0-9]|\$i -(lt|le) [0-9]' <<<"$body"; then
  echo "o Wait-Page de $wait compara com um número solto; a espera é o \$LoadSeconds."
  failed=1
fi
load=$(grep -oE '\[int\]\$LoadSeconds = [0-9]+' "$params" | grep -oE '[0-9]+$' || true)
limit=$(grep -oE 'PAGE_START_LIMIT: Duration = Duration::from_secs\([0-9]+\)' "$watch" | grep -oE '[0-9]+' || true)
asks=$(grep -oE 'PAGE_START_ASKS: u32 = [0-9]+' "$watch" | grep -oE '[0-9]+$' || true)
if [ -z "$load" ] || [ -z "$limit" ] || [ -z "$asks" ]; then
  echo "não deu pra ler o \$LoadSeconds de $params ou o PAGE_START_LIMIT e o PAGE_START_ASKS de $watch."
  failed=1
elif [ "$load" -lt $((limit * (asks + 1) + slowest_load)) ]; then
  echo "o \$LoadSeconds ($load s) desiste antes do vigia da página: ele pede o endereço do app $asks vezes, a cada $limit s, e a página ainda leva até $slowest_load s pra carregar, então a espera devia ser de pelo menos $((limit * (asks + 1) + slowest_load)) s (T9679)."
  failed=1
fi
if [ "$failed" -ne 0 ]; then exit 1; fi
echo "check-page-waits: toda espera de página do smoke passa pelo Wait-Page, com o \$LoadSeconds ($load s), que cobre o vigia da página."
