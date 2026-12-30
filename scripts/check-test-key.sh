#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../tauri"
if grep -rnE 'KeyPair|SigningKey' host/src --include='*.rs' | grep -vE '^[^:]*/tests(\.rs|/[a-z_]+\.rs):'; then
  echo "check-test-key: a crate do anfitrião não cria nem usa chave de assinar fora dos testes." >&2
  exit 1
fi
if out=$(cargo check -p bridge-host --release --example two_hosts --locked 2>&1); then
  echo "check-test-key: o exemplo com a chave de teste compilou em lançamento, e não devia." >&2
  exit 1
fi
if ! grep -q "the test order key never ships" <<<"$out"; then
  echo "$out"
  echo "check-test-key: o exemplo falhou, mas não pela trava da chave de teste." >&2
  exit 1
fi
echo "check-test-key: a chave de teste não compila em lançamento, como devia."
