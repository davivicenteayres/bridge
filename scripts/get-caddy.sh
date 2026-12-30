#!/usr/bin/env bash
set -euo pipefail
version=2.11.9
sum=0e85544340290a16ce4bfb76fe7d65e9de1bf3a6e67f5ccfff30b30d27ea4c73e078077b7bf3e58ae60b6b12e44327705287059c775bca5782e8ee85ea7edd75
to=${1:?"diz a pasta"}
name="caddy_${version}_linux_amd64.tar.gz"
file="$to/$name"
curl -fsSL --retry 3 -o "$file" "https://github.com/caddyserver/caddy/releases/download/v$version/$name"
echo "$sum  $file" | sha512sum -c --quiet
tar -xzf "$file" -C "$to" caddy
rm "$file"
