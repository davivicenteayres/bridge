#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
version=0.22.3
case "$(uname -s)" in
  MINGW* | MSYS*)
    triple=x86_64-pc-windows-msvc
    sha256=244ce1116e926a0c16dec32fffcaac92f6580c14768c8609c3be6861291d724c
    ;;
  *)
    echo "ci-cargo-deny: só sei baixar o cargo-deny $version pro runner do Windows; aqui é $(uname -s)." >&2
    exit 1
    ;;
esac
name=cargo-deny-$version-$triple
mkdir -p "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/cargo-deny"
cd "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/cargo-deny"
curl --fail --silent --show-error --location --retry 3 \
  --output "$name.tar.gz" \
  "https://github.com/EmbarkStudios/cargo-deny/releases/download/$version/$name.tar.gz"
echo "$sha256  $name.tar.gz" | sha256sum --check --strict -
tar -xzf "$name.tar.gz"
deny=$(pwd)/$name/cargo-deny
cd "$root/tauri"
"$deny" --version

fixture=$root/scripts/fixtures/deny-forbidden-license
if out=$("$deny" --manifest-path "$fixture/Cargo.toml" --locked --config "$root/tauri/deny.toml" check licenses 2>&1); then
  echo "$out"
  echo "ci-cargo-deny: a licença GPL-3.0-only do exemplo passou; a lista de licenças do tauri/deny.toml afrouxou." >&2
  exit 1
fi
if ! grep -q "GPL-3.0" <<<"$out"; then
  echo "$out"
  echo "ci-cargo-deny: o exemplo falhou, mas não por causa da licença GPL-3.0-only." >&2
  exit 1
fi
echo "ci-cargo-deny: o exemplo com GPL-3.0-only foi recusado, como devia."

known=$(dirname "$deny")/known-advisory
mkdir -p "$known/src"
: >"$known/src/lib.rs"
cat >"$known/Cargo.toml" <<'TOML'
[package]
name = "known-advisory"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
smallvec = "=0.6.9"

[workspace]
TOML
cargo generate-lockfile --manifest-path "$known/Cargo.toml"
if out=$("$deny" --manifest-path "$known/Cargo.toml" --locked --config "$root/tauri/deny.toml" check advisories 2>&1); then
  echo "$out"
  echo "ci-cargo-deny: o exemplo com uma crate de falha conhecida (smallvec 0.6.9) passou; os avisos da RustSec não estão valendo." >&2
  exit 1
fi
if ! grep -q "RUSTSEC-" <<<"$out"; then
  echo "$out"
  echo "ci-cargo-deny: o exemplo falhou, mas não por um aviso da RustSec." >&2
  exit 1
fi
echo "ci-cargo-deny: o exemplo com uma falha conhecida foi recusado ($(grep -o 'RUSTSEC-[0-9]*-[0-9]*' <<<"$out" | sort -u | tr '\n' ' ')), como devia."

"$deny" --manifest-path "$root/tauri/Cargo.toml" --locked --config "$root/tauri/deny.toml" check advisories licenses
