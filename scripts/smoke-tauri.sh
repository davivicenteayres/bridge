#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
seconds=${1:-10}
shift || true
bin="tauri/target/release/bundle/macos/Bridge.app/Contents/MacOS/bridge"
shots="tauri/target/smoke"
sha=${SMOKE_SHA:-$(git rev-parse HEAD)}
if ! [[ "$sha" =~ ^[0-9a-f]{7,40}$ ]]; then
  echo "SMOKE_SHA devia ser um sha do git, e é '$sha'." >&2
  exit 1
fi
sha=${sha:0:7}
wanted="Você está no Mac."
if [ ! -x "$bin" ]; then
  echo "não achei $bin. Monte antes: (cd tauri && bun run tauri build --bundles app)" >&2
  exit 1
fi
rm -rf "$shots"
mkdir -p "$shots"
log=$(mktemp -t bridge-tauri-smoke)
"$bin" ${@+"$@"} >"$log" 2>&1 &
pid=$!
settings="$HOME/Library/Application Support/KiwiBridge/settings.json"
made_settings=""
trap 'kill -9 "$pid" 2>/dev/null || true; rm -f "$log"; [ -z "$made_settings" ] || rm -f "$settings"' EXIT

read_window() {
  screencapture -x "$shots/bridge-macos-$sha.png" 2>/dev/null || return 0
  swift scripts/read-image-text.swift "$shots/bridge-macos-$sha.png" 2>&1 || true
}

for ((i = 1; i <= seconds; i++)); do
  sleep 1
  if ! kill -0 "$pid" 2>/dev/null; then
    code=0
    wait "$pid" || code=$?
    echo "o app fechou sozinho em ${i} s (saída $code). O que ele escreveu:" >&2
    cat "$log" >&2
    exit 1
  fi
done
texts=""
for ((i = 0; i < 6; i++)); do
  texts=$(read_window)
  if grep -qxF "$wanted" <<<"$texts"; then break; fi
  sleep 3
done
if ! grep -qxF "$wanted" <<<"$texts"; then
  echo "a janela não mostra '$wanted'. O texto lido da imagem da tela ($shots/bridge-macos-$sha.png):" >&2
  echo "$texts" >&2
  echo "O que o app escreveu:" >&2
  cat "$log" >&2
  echo "O que o WebKit registrou no último minuto:" >&2
  log show --last 1m --style compact --predicate 'process CONTAINS "WebKit" OR process == "bridge"' 2>/dev/null | grep -iE "refused|violat|content security|crash|iosurface" | tail -20 >&2 || true
  exit 1
fi
if [ "${1:-}" = "--demo" ] && ! grep -qF "Demonstra" <<<"$texts"; then
  echo "na demonstração, o rodapé devia dizer 'Demonstração'. O texto lido ($shots/bridge-macos-$sha.png):" >&2
  echo "$texts" >&2
  exit 1
fi
left="${TMPDIR:-/tmp}"
left="${left%/}/bridge-demo-$pid"
if [ "${1:-}" = "--demo" ] && [ ! -d "$left" ]; then
  echo "na demonstração, a pasta $left devia existir com o app aberto." >&2
  exit 1
fi
kill "$pid"
for ((i = 0; i < 50; i++)); do
  kill -0 "$pid" 2>/dev/null || break
  sleep 0.1
done
if kill -0 "$pid" 2>/dev/null; then
  echo "o app (pid $pid) não fechou em 5 s depois do pedido." >&2
  exit 1
fi
wait "$pid" 2>/dev/null || true
if [ "${1:-}" = "--demo" ] && [ -e "$left" ]; then
  echo "a demonstração fechou e deixou a pasta $left pra trás." >&2
  exit 1
fi
echo "a Bridge em Tauri abriu, ficou de pé ${seconds} s, mostrou '$wanted' e fechou (pid $pid)."

if [ "${1:-}" = "--demo" ]; then
  for section in bridge presets requests history settings; do
    "$bin" --demo --section "$section" >"$log" 2>&1 &
    pid=$!
    sleep 6
    if ! kill -0 "$pid" 2>/dev/null; then
      echo "na demonstração, o app fechou sozinho na aba '$section'. O que ele escreveu:" >&2
      cat "$log" >&2
      exit 1
    fi
    screencapture -x "$shots/bridge-macos-$section-$sha.png" 2>/dev/null || true
    kill "$pid"
    wait "$pid" 2>/dev/null || true
  done
  "$bin" --demo --section agents --demo-new-session >"$log" 2>&1 &
  pid=$!
  sheet="$shots/bridge-macos-new-session-$sha.png"
  title="Nova sessão no Mac"
  texts=""
  for ((i = 0; i < 6; i++)); do
    sleep 3
    if ! kill -0 "$pid" 2>/dev/null; then
      echo "com --demo-new-session, o app fechou sozinho. O que ele escreveu:" >&2
      cat "$log" >&2
      exit 1
    fi
    screencapture -x "$sheet" 2>/dev/null || true
    texts=$(swift scripts/read-image-text.swift "$sheet" 2>&1 || true)
    if grep -qxF "$title" <<<"$texts"; then break; fi
  done
  kill "$pid"
  wait "$pid" 2>/dev/null || true
  if ! grep -qxF "$title" <<<"$texts"; then
    echo "com --demo-new-session, a aba Agentes devia abrir a folha '$title'. O texto lido ($sheet):" >&2
    echo "$texts" >&2
    exit 1
  fi
  "$bin" --demo --demo-approval --section bridge >"$log" 2>&1 &
  pid=$!
  sleep 6
  if ! kill -0 "$pid" 2>/dev/null; then
    echo "na demonstração, o app fechou sozinho com o cartão de aprovação. O que ele escreveu:" >&2
    cat "$log" >&2
    exit 1
  fi
  said=""
  for ((i = 0; i < 6; i++)); do
    screencapture -x "$shots/bridge-macos-approval-$sha.png" 2>/dev/null || true
    said=$(swift scripts/read-image-text.swift "$shots/bridge-macos-approval-$sha.png" 2>&1 || true)
    if grep -qF "Aprovar com o Windows Hello" <<<"$said"; then break; fi
    sleep 3
  done
  if ! grep -qF "Aprovar com o Windows Hello" <<<"$said"; then
    echo "com --demo-approval, a tela devia mostrar o cartão com 'Aprovar com o Windows Hello'. O texto lido do print:" >&2
    echo "$said" >&2
    kill "$pid"
    exit 1
  fi
  kill "$pid"
  wait "$pid" 2>/dev/null || true
  "$bin" --demo --demo-ask --section agents >"$log" 2>&1 &
  pid=$!
  sleep 6
  if ! kill -0 "$pid" 2>/dev/null; then
    echo "na demonstração, o app fechou sozinho com a pergunta da primeira abertura. O que ele escreveu:" >&2
    cat "$log" >&2
    exit 1
  fi
  said=""
  for ((i = 0; i < 6; i++)); do
    screencapture -x "$shots/bridge-macos-ask-$sha.png" 2>/dev/null || true
    said=$(swift scripts/read-image-text.swift "$shots/bridge-macos-ask-$sha.png" 2>&1 || true)
    if grep -qF "aceitar sozinha" <<<"$said"; then break; fi
    sleep 3
  done
  if ! grep -qF "aceitar sozinha" <<<"$said"; then
    echo "com --demo-ask, a tela devia mostrar a pergunta da primeira abertura. O texto lido do print:" >&2
    echo "$said" >&2
    kill "$pid"
    exit 1
  fi
  kill "$pid"
  wait "$pid" 2>/dev/null || true
  code=0
  "$bin" --demo --section ponte >"$log" 2>&1 || code=$?
  if [ "$code" = 0 ] || ! grep -q "As abas são: agents, bridge" "$log"; then
    echo "um --section desconhecido devia sair com erro e listar as abas (saída $code):" >&2
    cat "$log" >&2
    exit 1
  fi
  echo "tirei um print de cada aba da demonstração, da folha Nova sessão e do cartão de aprovação em $shots, e um --section desconhecido sai com erro."
fi

if [ "${1:-}" = "--demo" ]; then
  if [ ! -e "$settings" ]; then
    mkdir -p "$(dirname "$settings")"
    printf '{"aceitaAvisos":false}\n' >"$settings"
    made_settings=1
  fi
  "$bin" >"$log" 2>&1 &
  pid=$!
  sleep "$seconds"
  if ! kill -0 "$pid" 2>/dev/null; then
    echo "fora da demonstração, o app fechou sozinho. O que ele escreveu:" >&2
    cat "$log" >&2
    exit 1
  fi
  real=""
  for ((i = 0; i < 6; i++)); do
    screencapture -x "$shots/bridge-macos-real-$sha.png" 2>/dev/null || true
    real=$(swift scripts/read-image-text.swift "$shots/bridge-macos-real-$sha.png" 2>&1 || true)
    if grep -qxF "$wanted" <<<"$real"; then break; fi
    sleep 3
  done
  if ! grep -qxF "$wanted" <<<"$real" || grep -qF "Demonstra" <<<"$real"; then
    echo "fora da demonstração, a janela devia mostrar '$wanted' e nunca 'Demonstração'. O texto lido ($shots/bridge-macos-real-$sha.png):" >&2
    echo "$real" >&2
    exit 1
  fi
  if ! grep -qF "fala com o Windows" <<<"$real" || grep -qiE "^Windows.*conectado" <<<"$real"; then
    echo "fora da demonstração, o rodapé do Mac devia dizer 'Esta Bridge ainda não fala com o Windows', nunca 'Windows · conectado'. O texto lido ($shots/bridge-macos-real-$sha.png):" >&2
    echo "$real" >&2
    exit 1
  fi
  kill "$pid"
  wait "$pid" 2>/dev/null || true
  echo "fora da demonstração, o rodapé não diz 'Demonstração' nem 'Windows · conectado'."
fi
