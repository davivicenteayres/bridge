#!/usr/bin/env bash
set -euo pipefail
to=${1:?"diz a pasta"}
[ "$(uname -s)-$(uname -m)" = Linux-x86_64 ] || { echo "pack-server: só em Linux x86, no CI." >&2; exit 2; }
. /etc/os-release
[ "$ID $VERSION_ID" = "ubuntu 24.04" ] || { echo "pack-server: monta-se no Ubuntu 24.04, para correr nele e nos mais novos; isto é $ID $VERSION_ID." >&2; exit 2; }
to=$(mkdir -p "$to" && cd "$to" && pwd)
cd "$(dirname "$0")/../tauri"
cargo build --release -p bridge-accounts -p bridge-relay --bins --locked
folder="$to/bridge-servidor"
rm -rf "${folder:?}"
mkdir "$folder"
../scripts/get-caddy.sh "$folder"
install -m 755 target/release/bridge-accounts target/release/bridge-relay accounts/front/bridge-servidor "$folder/"
install -m 644 accounts/front/Caddyfile accounts/front/place.example accounts/front/*.service "$folder/"
tar -C "$to" --owner=0 --group=0 --numeric-owner -czf "$to/bridge-servidor.tar.gz" bridge-servidor
(cd "$to" && sha256sum bridge-servidor.tar.gz | tee bridge-servidor.tar.gz.sha256)
