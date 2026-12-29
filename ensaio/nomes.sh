set -u
key="$HOME/.ssh/id_ed25519"
command=$(cat ensaio/claude.txt)
bad=0; n=0
while read -r name sent; do
  n=$((n + 1))
  printf '%s\n' "$sent" | ssh -i "$key" -o BatchMode=yes -o StrictHostKeyChecking=accept-new "$USERNAME@localhost" "$command" > out.txt 2> err.txt
  code=$?
  got=$(tr -d '\r\0' < out.txt | grep '^arg=' | sed 's/^arg=//')
  total=$(printf '%s\n' "$got" | wc -l | tr -d ' ')
  if [ $code = 0 ] && [ "$(printf '%s\n' "$got" | sed -n 5p)" = "$name" ] && [ "$total" = 6 ]; then
    echo "ok    nome $(printf '%s' "$name" | base64 -d)"
  else
    bad=$((bad + 1)); echo "ERRO  nome $(printf '%s' "$name" | base64 -d) (código $code, $total argumentos)"; head -c 600 err.txt
  fi
done < ensaio/nomes.txt
echo "nomes: $n, erros: $bad"; [ $bad = 0 ] && [ $n = 5 ]
