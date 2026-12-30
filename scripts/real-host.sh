#!/usr/bin/env bash
set -euo pipefail
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "real-host: abre o bridge-host na rede, e por isso só corre no CI." >&2; exit 1; }
cd "$(dirname "$0")/../tauri"
out=$(mktemp -d "$RUNNER_TEMP/real-host.XXXXXX")
cargo build -p bridge-host --bin bridge-host --locked
case "$(uname -s)" in
  Darwin)
    mkdir -p "$out/home/Library/Application Support" "$out/empty/Library/Application Support"
    KB_LIST_TO="$out/home/Library/Application Support/KiwiBridge/computers" KB_KEYS_TO="$out/keys.json" \
      cargo test -p bridge-host --lib --locked -- --ignored --exact keyring::tests::leaves_a_list_for_the_mac
    [ -f "$out/home/Library/Application Support/KiwiBridge/computers/computers.json" ]
    cd ..
    KB_REAL_HOST="$PWD/tauri/target/debug/bridge-host" KB_REAL_HOMES="$out" swift test --filter RealHostTests | tee "$out/said.txt"
    grep -q "2 tests" "$out/said.txt"
    if grep -q "skipped" "$out/said.txt"; then echo "real-host: o teste do Mac foi saltado." >&2; exit 1; fi
    ;;
  Linux)
    export XDG_DATA_HOME="$out/data"
    KB_REAL_HOST="$PWD/target/debug" KB_REAL_DATA="$XDG_DATA_HOME" \
      cargo test -p bridge-host --test real_host --locked -- --ignored
    ;;
  *)
    exe=$(cargo test -p bridge-host --test real_host --no-run --locked --message-format=json | grep '"name":"real_host"' | sed -E 's/.*"executable":"([^"]+)".*/\1/' | sed 's/\\\\/\\/g')
    [ -n "$exe" ]
    cp "$(cygpath -u "$exe")" "$out/real_host.exe"
    cp target/debug/bridge-host.exe "$out/"
    pwsh -NoProfile -File ../scripts/real-host-as-a-person.ps1 -Folder "$(cygpath -w "$out")"
    ;;
esac
