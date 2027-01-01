#!/usr/bin/env bash
set -euo pipefail
usage="version.sh [COMMIT] | --of SEGUNDOS | --newer-than VERSÃO [COMMIT]"
fail() {
  echo "version: $1" >&2
  exit 1
}
of() {
  local since=$(($1 - 1767225600))
  [ "$since" -ge 0 ] || fail "o commit é anterior a 2026: o relógio de quem o fez estava errado."
  [ $((since / 86400)) -le 65535 ] || fail "o dia já não cabe na versão de um programa do Windows."
  echo "0.$((since / 86400)).$((since % 86400 / 60))"
}
here() {
  of "$(git log -1 --format=%ct "${1:-HEAD}")"
}
case ${1:-} in
  --of)
    [[ ${2:-} =~ ^[0-9]{1,12}$ ]] || fail "$usage"
    of "$2"
    ;;
  --newer-than)
    [[ ${2:-} =~ ^0\.(0|[1-9][0-9]{0,4})\.(0|[1-9][0-9]{0,4})$ ]] || fail "$usage"
    day=${BASH_REMATCH[1]} minute=${BASH_REMATCH[2]}
    now=$(here "${3:-}")
    IFS=. read -r _ new_day new_minute <<<"$now"
    if [ "$new_day" -lt "$day" ] || { [ "$new_day" -eq "$day" ] && [ "$new_minute" -le "$minute" ]; }; then
      fail "a $now não é mais nova do que a $2, que já saiu. O relógio de quem fez o commit pode estar atrasado."
    fi
    echo "$now"
    ;;
  -*) fail "$usage" ;;
  *) here "${1:-}" ;;
esac
