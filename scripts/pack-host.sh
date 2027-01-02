#!/usr/bin/env bash
set -euo pipefail
whole=
[ $# -eq 3 ] || { echo "uso: scripts/pack-host.sh PROGRAMA x86_64|aarch64 PASTA_DE_SAIDA" >&2; exit 2; }
program=$1 arch=$2 to=$3
fail() {
  echo "pack-host: $1" >&2
  exit 1
}
case $arch in x86_64 | aarch64) ;; *) fail "só há pacotes para x86_64 e aarch64, e veio $arch." ;; esac
[ -f "$program" ] || fail "não achei $program."
what=$(file -b "$program")
case $what in
  *"statically linked"* | *"static-pie linked"*) ;;
  *) fail "o programa precisa de bibliotecas do sistema, e não abriria em todos os Linux: $what" ;;
esac
case $arch:$what in
  x86_64:*x86-64* | aarch64:*aarch64*) ;;
  *) fail "o programa não é para $arch: $what" ;;
esac
work=$(mktemp -d)
trap 'rm -rf "${work:?}"; [ -n "$whole" ] || exit 1' EXIT
install -m 755 "$program" "$work/bridge-host"
name="bridge-host-linux-$arch.tar.gz"
mkdir -p "$to"
tar --create --directory "$work" --sort=name --owner=0 --group=0 --numeric-owner --mtime="@${SOURCE_DATE_EPOCH:-0}" bridge-host | gzip -n9 >"$to/$name"
(cd "$to" && sha256sum "$name" >"$name.sha256")
echo "pack-host: $(cat "$to/$name.sha256"), $(stat -c %s "$to/$name") bytes"
whole=yes
