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
shows "a CPU é a mediana e a memória, o pico" "pico de 73.0 MB, o maior das 3 medidas, e 0.45% de CPU de média em 1 s, a mediana delas (71.0 MB de média)"

weigh passa "uma CPU alta solta não derruba" $'70.0 0.40 7 71.0 1\n70.0 1.50 7 71.0 1\n70.0 0.50 7 71.0 1\n'
shows "a mediana ignora a medida alta solta" "e 0.50% de CPU de média em 1 s, a mediana delas"
weigh falha "duas CPUs altas derrubam" $'70.0 1.20 7 71.0 1\n70.0 0.40 7 71.0 1\n70.0 1.50 7 71.0 1\n'
shows "a mediana de duas altas passa do teto" "e 1.20% de CPU de média em 1 s, a mediana delas"
shows "o teto estourado aparece no log" "passou do teto."

weigh falha "um pico de memória acima do teto derruba, mesmo numa medida só" $'80.0 0.40 7 81.0 1\n140.0 0.40 7 160.0 1\n90.0 0.40 7 91.0 1\n'
shows "o pico é o maior das três" "pico de 160.0 MB, o maior das 3 medidas"
weigh passa "a memória que cai entre as medidas não esconde o pico, e o pico abaixo do teto passa" $'140.0 0.40 7 149.0 1\n90.0 0.40 7 100.0 1\n50.0 0.40 7 60.0 1\n'
shows "o pico vale, e não a mediana da média" "pico de 149.0 MB, o maior das 3 medidas, e 0.40% de CPU de média em 1 s, a mediana delas (90.0 MB de média)"

got=passa
WEIGH_SAMPLES=2 WEIGH_PROCESS=$work/fake scripts/weigh-tauri.sh --running $$ >/dev/null 2>&1 || got=falha
[ "$got" = falha ] || { echo "  - WEIGH_SAMPLES par devia ser recusado"; failed=$((failed + 1)); }

if [ "$failed" -gt 0 ]; then
  echo "test-weigh: $failed caso(s) da pesagem não se comportam como o docs/codigo.md diz." >&2
  exit 1
fi
echo "test-weigh: a CPU vale pela mediana de 3 medidas (uma alta solta não derruba, duas derrubam) e a memória pelo pico."
