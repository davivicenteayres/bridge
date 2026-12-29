set -u
key="$HOME/.ssh/id_ed25519"
command=$(cat ensaio/comando.txt)
kiwi="$(cygpath -u "$USERPROFILE")/.kiwi"
bad=0
call() {
  printf '%s\n' "$(printf '%s' "$1" | base64 -w0)" | ssh -i "$key" -o BatchMode=yes -o StrictHostKeyChecking=accept-new -o ConnectTimeout=10 \
    "$USERNAME@localhost" "$command" > out.txt 2> err.txt
  code=$?
  said=$(tr -d '\r\0' < out.txt | grep -v '^$')
}
want() {
  if [ "$2" = "$3" ]; then echo "ok    $1"; else
    bad=$((bad + 1)); echo "ERRO  $1"; echo "      esperava: $2"; echo "      veio:     $3"; head -c 600 err.txt
  fi
}
[ -e "$kiwi" ] && { echo "já existe $kiwi"; exit 1; }
list='{"op":"run","exe":"kiwi","argline":"seat list --all --json"}'
call "$list"; want "sem kiwi: código" 127 $code
call '{"op":"identities"}'; want "nunca teve kiwi: código" 0 $code; want "nunca teve kiwi" "identities=0" "$said"
mkdir -p "$kiwi"
call '{"op":"identities"}'; want ".kiwi sem identities" "identities=0" "$said"
mkdir -p "$kiwi/identities/sala"
call '{"op":"identities"}'; want "já usou o kiwi: código" 0 $code; want "já usou o kiwi" "identities=1" "$said"
call "$list"; want "já usou, mas o exe sumiu: código" 127 $code
call '{"op":"nada"}'; want "pedido desconhecido: código" 2 $code
echo "erros: $bad"; [ $bad = 0 ]
