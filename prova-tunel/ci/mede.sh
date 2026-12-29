#!/usr/bin/env bash
set -uo pipefail
bin=$1
other=recebido/endereco/endereco.json
failed=0
run() {
  echo
  echo "== $1"
  shift
  "$bin" "$@" || { echo "FALHOU (saída $?)"; failed=1; }
}
run "caminho livre, servidor público, identidade na lista" liga --outro $other --key chave.bin
run "só pela passagem pública" liga --outro $other --key chave.bin --caminho passagem
run "identidade fora da lista" recusa --outro $other --codigo 41
run "sem ML-KEM deste lado, com o servidor público: recusa depois de negociar" recusa --outro $other --key chave.bin --cifra classica --exige-pq nao --codigo 42
run "só ML-KEM também na ligação ao servidor público" liga --outro $other --key chave.bin --cifra so-pq --voltas 20 --caminho passagem
exit $failed
