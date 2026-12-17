#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
failed=0
work=$(mktemp -d -t bridge-test-weigh)
trap 'rm -rf "$work"' EXIT
cat >"$work/fake" <<'FAKE'
#!/usr/bin/env bash
n=$(($(cat "$FAKE_DIR/count") + 1))
echo "$n" >"$FAKE_DIR/count"
sed -n "${n}p" "$FAKE_DIR/weights"
FAKE
chmod +x "$work/fake"

weigh() {
  local want=$1 what=$2 weights=$3 got=passa
  printf '%s' "$weights" >"$work/weights"
  echo 0 >"$work/count"
  output=$(FAKE_DIR=$work WEIGH_PROCESS=$work/fake WEIGH_SECONDS=1 scripts/weigh-tauri.sh --running $$ 2>&1) || got=falha
  if [ "$got" != "$want" ]; then
    echo "  - a pesagem devia dar '$want' e deu '$got': $what"
    printf '      %s\n' "${output//$'\n'/$'\n'      }"
    failed=$((failed + 1))
  fi
}
shows() {
  local what=$1 line=$2
  if ! grep -qF -- "$line" <<<"$output"; then
    echo "  - a pesagem devia mostrar '$line': $what"
    printf '      %s\n' "${output//$'\n'/$'\n'      }"
    failed=$((failed + 1))
  fi
}

weigh passa "três medidas baixas" $'70.0 0.40 7 71.0 1\n71.0 0.45 7 72.0 1\n72.0 0.50 7 73.0 1\n'
shows "cada medida aparece no log" "medida 1 de 3: 70.0 MB (pico 71.0 MB) e 0.40% de CPU"
shows "cada medida aparece no log" "medida 3 de 3: 72.0 MB (pico 73.0 MB) e 0.50% de CPU"
shows "a conta é a mediana" "71.0 MB (pico 73.0 MB) e 0.45% de CPU de média em 1 s, a mediana de 3 medidas"

weigh passa "uma CPU alta solta não derruba" $'70.0 0.40 7 71.0 1\n70.0 1.50 7 71.0 1\n70.0 0.50 7 71.0 1\n'
shows "a mediana ignora a medida alta solta" "e 0.50% de CPU de média em 1 s, a mediana de 3 medidas"
weigh falha "duas CPUs altas derrubam" $'70.0 1.20 7 71.0 1\n70.0 0.40 7 71.0 1\n70.0 1.50 7 71.0 1\n'
shows "a mediana de duas altas passa do teto" "e 1.20% de CPU de média em 1 s, a mediana de 3 medidas"
shows "o teto estourado aparece no log" "passou do teto."

weigh passa "uma memória alta solta não derruba" $'200.0 0.40 7 210.0 1\n80.0 0.40 7 81.0 1\n90.0 0.40 7 91.0 1\n'
shows "o pico é o maior das três" "90.0 MB (pico 210.0 MB)"
weigh falha "duas memórias altas derrubam" $'200.0 0.40 7 210.0 1\n80.0 0.40 7 81.0 1\n160.0 0.40 7 161.0 1\n'

got=passa
WEIGH_SAMPLES=2 WEIGH_PROCESS=$work/fake scripts/weigh-tauri.sh --running $$ >/dev/null 2>&1 || got=falha
[ "$got" = falha ] || { echo "  - WEIGH_SAMPLES par devia ser recusado"; failed=$((failed + 1)); }

if [ "$failed" -gt 0 ]; then
  echo "test-weigh: $failed caso(s) da pesagem não se comportam como o docs/codigo.md diz." >&2
  exit 1
fi
echo "test-weigh: a pesagem usa a mediana de 3 medidas; uma alta solta não derruba e duas derrubam."
