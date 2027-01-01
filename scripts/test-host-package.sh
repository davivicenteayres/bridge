#!/usr/bin/env bash
set -euo pipefail
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "test-host-package: baixa e abre outros Linux, só corre no CI." >&2; exit 2; }
[ $# -eq 3 ] || { echo "uso: scripts/test-host-package.sh PASTA x86_64|aarch64 VERSÃO" >&2; exit 2; }
from=$(cd "$1" && pwd) name="bridge-host-linux-$2.tar.gz" version=$3
fail() {
  echo "test-host-package: $1" >&2
  exit 1
}
(cd "$from" && sha256sum --check --strict "$name.sha256") || fail "a soma não confere"
[ "$(tar --list --gzip --file "$from/$name")" = bridge-host ] || fail "o pacote traz mais do que o programa"
work=$(mktemp -d)
chmod 755 "$work"
tar --extract --gzip --file "$from/$name" --directory "$work"
[ "$(stat -c %a "$work/bridge-host")" = 755 ] || fail "o programa não vem pronto a abrir"
for image in alpine:3 debian:11-slim ubuntu:20.04 ubuntu:26.04 fedora:latest amazonlinux:2; do
  docker pull --quiet "$image" >/dev/null
  said=$(docker run --rm --network none --user 1000:1000 --env HOME=/tmp --volume "$work/bridge-host:/bridge-host:ro" "$image" /bridge-host version) || fail "não abriu em $image"
  [ "$said" = "$version" ] || fail "em $image diz que é a $said, e devia ser a $version"
  echo "test-host-package: $image abre a $said"
done
