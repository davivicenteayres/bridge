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
if out=$(cargo check -p bridge-host --release --features keys-from-the-bridge --locked 2>&1); then
  echo "check-test-key: as chaves de fora do chip compilaram em lançamento, e não deviam." >&2
  exit 1
fi
if ! grep -q "keys from the bridge are only for the proof and never ship" <<<"$out"; then
  echo "$out"
  echo "check-test-key: o programa da prova falhou, mas não pela trava das chaves." >&2
  exit 1
fi
if out=$(cargo check -p bridge-host --release --features relay-trusts-the-system --locked 2>&1); then
  echo "check-test-key: a lista de certificados do sistema no relé compilou em lançamento, e não devia." >&2
  exit 1
fi
if ! grep -q "a relay trusted by the system list is only for the proof and never ships" <<<"$out"; then
  echo "$out"
  echo "check-test-key: o programa da prova falhou, mas não pela trava da lista do relé." >&2
  exit 1
fi
echo "check-test-key: a chave de teste, as chaves de fora do chip e a lista do sistema no relé não compilam em lançamento, como deviam."
