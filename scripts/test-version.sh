#!/usr/bin/env bash
set -euo pipefail
whole=
version="$(cd "$(dirname "$0")" && pwd)/version.sh"
box=$(mktemp -d)
trap 'rm -rf "${box:?}"; [ -n "$whole" ] || exit 1' EXIT
fail() {
  echo "test-version: $1" >&2
  exit 1
}
is() { [ "$("$version" --of "$1")" = "$2" ] || fail "$1 devia dar $2, e deu $("$version" --of "$1")"; }
is 1767225600 0.0.0
is 1767225659 0.0.0
is 1767225660 0.0.1
is 1767311999 0.0.1439
is 1767312000 0.1.0
is 1798761600 0.365.0
"$version" --of 1767225599 2>/dev/null && fail "aceitou um commit de antes de 2026"
"$version" --of 7429536000 2>/dev/null && fail "aceitou um dia que o Windows não guarda"

cd "$box"
git init -q
commit() {
  GIT_AUTHOR_DATE="$1" GIT_COMMITTER_DATE="$2" git -c user.name=x -c user.email=x@example.invalid commit -q --allow-empty -m x
}
commit "2026-03-01T00:00:00 +0000" "2026-01-02T00:05:00 +0000"
[ "$("$version")" = 0.1.5 ] || fail "devia contar a data de quem gravou o commit"
for zone in UTC America/Sao_Paulo Asia/Tokyo; do
  [ "$(TZ=$zone "$version")" = 0.1.5 ] || fail "em $zone a versão é outra"
done
commit "2026-01-01T00:00:00 +0000" "2026-01-01T21:06:00 -0300"
[ "$("$version")" = 0.1.6 ] || fail "devia contar em UTC"
[ "$("$version" --newer-than 0.1.5)" = 0.1.6 ] || fail "a 0.1.6 é mais nova do que a 0.1.5"
for last in 0.1.6 0.1.7 0.2.0 0.10.0; do
  "$version" --newer-than "$last" 2>/dev/null && fail "aceitou a 0.1.6 depois da $last"
done
[ "$("$version" --newer-than 0.0.1439)" = 0.1.6 ] || fail "um dia mais conta mais do que os minutos"
"$version" --newer-than 0.1 2>/dev/null && fail "aceitou uma versão mal escrita"
echo "test-version: a versão sobe com a data de quem gravou o commit, igual em qualquer fuso."
whole=yes
