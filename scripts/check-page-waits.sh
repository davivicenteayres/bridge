#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
smoke=${1:-scripts/smoke-tauri.ps1}
wait=${2:-scripts/page-wait.ps1}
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
if [ "$failed" -ne 0 ]; then exit 1; fi
echo "check-page-waits: toda espera de página do smoke passa pelo Wait-Page, com o \$LoadSeconds."
