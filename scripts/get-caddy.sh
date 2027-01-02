#!/usr/bin/env bash
set -euo pipefail
version=2.11.9
to=${1:?"diz a pasta"}
case $(uname -s)-$(uname -m) in
  Linux-aarch64)
    name="caddy_${version}_linux_arm64.tar.gz"
    sum=9e5e76d7888542924de2c25353ae87c5f77e2a22c5b1198633cae13688922282e05383d142599205c88d8d80eee5e967d291214d7abce4835329a191b20dd6e0
    ;;
  Linux-x86_64)
    name="caddy_${version}_linux_amd64.tar.gz"
    sum=0e85544340290a16ce4bfb76fe7d65e9de1bf3a6e67f5ccfff30b30d27ea4c73e078077b7bf3e58ae60b6b12e44327705287059c775bca5782e8ee85ea7edd75
    ;;
  MINGW* | MSYS*)
    name="caddy_${version}_windows_amd64.zip"
    sum=98753d5d42650383d00619ac70917a217141f9e92314185bf6c1b8b439cfcfdf8393da0ebb4675c8cb3b23d29a19aabe99dc5aca64fa1bfc3a1ba22509b06871
    ;;
  *) echo "get-caddy: só para o CI, em Linux ou Windows." >&2; exit 2 ;;
esac
file="$to/$name"
curl -fsSL --retry 3 -o "$file" "https://github.com/caddyserver/caddy/releases/download/v$version/$name"
echo "$sum  $file" | sha512sum -c --quiet
case $name in
  *.zip) "$(cygpath -u "$SYSTEMROOT")/System32/tar.exe" -xf "$(cygpath -w "$file")" -C "$(cygpath -w "$to")" caddy.exe ;;
  *) tar -xzf "$file" -C "$to" caddy ;;
esac
rm "$file"
