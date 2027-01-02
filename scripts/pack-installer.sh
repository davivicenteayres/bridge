#!/usr/bin/env bash
set -euo pipefail
usage() {
  echo "uso: scripts/pack-installer.sh PASTA_DO_NSIS PASTA_DE_SAIDA" >&2
  echo "Copia o único *-setup.exe da pasta do NSIS pra pasta de saída, com o NOME.sha256 ao lado" >&2
  echo "(a linha do sha256sum, que o sha256sum -c confere) e o texto de como abrir, e escreve o sha256 na saída." >&2
  echo "Sai com 1 se não houver exatamente um instalador, e com 2 se o uso estiver errado." >&2
}
[ $# -eq 2 ] || {
  usage
  exit 2
}
from=$1
to=$2
shopt -s nullglob
found=("$from"/*-setup.exe)
if [ ${#found[@]} -ne 1 ]; then
  echo "pack-installer: esperava um instalador (*-setup.exe) em $from e achei ${#found[@]}." >&2
  exit 1
fi
installer=${found[0]}
name=$(basename "$installer")
if command -v sha256sum >/dev/null 2>&1; then
  hash=$(sha256sum <"$installer")
else
  hash=$(shasum -a 256 <"$installer")
fi
hash=${hash%% *}
case $hash in
  *[!0-9a-f]* | "")
    echo "pack-installer: o sha256 de $name não saiu em hexadecimal: $hash" >&2
    exit 1
    ;;
esac
[ ${#hash} -eq 64 ] || {
  echo "pack-installer: o sha256 de $name não tem 64 dígitos: $hash" >&2
  exit 1
}
mkdir -p "$to"
cp "$installer" "$to/$name"
cp "$(dirname "${BASH_SOURCE[0]}")/../Resources/open-on-windows.md" "$to/"
printf '%s  %s\n' "$hash" "$name" >"$to/$name.sha256"
echo "pack-installer: $name sha256 $hash"
