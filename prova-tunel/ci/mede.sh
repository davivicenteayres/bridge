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

echo
echo "== o outro lado só fala X25519: quem liga é que recusa, e nada nosso sai"
"$bin" atende --saida fraco.json --cifra classica --exige-pq nao --segundos 60 > fraco.log 2>&1 &
weak=$!
for _ in $(seq 1 40); do [ -s fraco.json ] && break; sleep 1; done
"$bin" liga --outro fraco.json --key chave.bin > recusa.log 2>&1 && { echo "FALHOU: ligou sem ML-KEM"; failed=1; }
cat recusa.log
grep -q "RECUSADO .*grupo negociado Some(X25519)," recusa.log || { echo "FALHOU: o motivo não foi o grupo"; failed=1; }
wait $weak
echo "-- o lado sem ML-KEM viu:"
cat fraco.log
grep -q "total entregue ao programa: 0 bytes" fraco.log || { echo "FALHOU: chegou dado nosso"; failed=1; }
exit $failed
