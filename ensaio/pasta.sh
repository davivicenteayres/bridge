set -u
key="$HOME/.ssh/id_ed25519"
command=$(cat ensaio/comando.txt)
data="$(cygpath -u "$APPDATA")/KiwiBridge"
saved="$data/default-folder.json"
opened="$data/opened-folders.json"
bridge="$USERPROFILE\\Bridge"
unix_bridge=$(cygpath -u "$bridge")
bad=0

call() {
  printf '%s\n' "$1" | ssh -i "$key" -o BatchMode=yes -o StrictHostKeyChecking=accept-new -o ConnectTimeout=10 \
    "$USERNAME@localhost" "$command" > out.txt 2> err.txt
  code=$?
}
field() { tr -d '\r\0' < out.txt | sed -n "s/^$1=//p" | base64 -d; }
want() {
  if [ "$2" = "$3" ]; then echo "ok    $1"; else
    bad=$((bad + 1)); echo "ERRO  $1"; echo "      esperava: $2"; echo "      veio:     $3"; head -c 600 err.txt
  fi
}
put() { mkdir -p "$data"; printf '%s' "$1" > "$saved"; }
exists() { [ -d "$1" ] && echo sim || echo nao; }

rm -rf "$data"
[ -e "$unix_bridge" ] && { echo "já existe $bridge"; exit 1; }
call look
want "primeira vez, look: código" 0 $code
want "primeira vez, look: pasta de fábrica" "$bridge" "$(field folder)"
want "primeira vez, look: home" "$USERPROFILE" "$(field home)"
want "primeira vez, look: sem lista" "" "$(field used)"
want "look não cria a pasta" nao "$(exists "$unix_bridge")"
call ready
want "ready: código" 0 $code
want "ready cria a pasta" sim "$(exists "$unix_bridge")"
echo oi > "$unix_bridge/fica.txt"
call ready
want "ready de novo: código" 0 $code
want "ready de novo não mexe no que há dentro" oi "$(cat "$unix_bridge/fica.txt")"

list='{"windows":["C:\\código\\meu projeto","D:\\ação ☂\\ímã"],"mac":["/Users/dev/maçã"]}'
mkdir -p "$data"; printf '%s' "$list" > "$opened"
call look
want "lista com acento e espaço: código" 0 $code
want "lista com acento e espaço: inteira" "$list" "$(field used)"

chosen='C:\pasta padrão\ação e espaço'
mkdir -p "$(cygpath -u "$chosen")"
put '{"folder":"C:\\pasta padrão\\ação e espaço"}'
call ready
want "escolhida com acento e espaço: código" 0 $code
want "escolhida com acento e espaço: caminho" "$chosen" "$(field folder)"
rmdir "$(cygpath -u "$chosen")"
call ready
want "escolhida que sumiu, ready: código" 5 $code
want "escolhida que sumiu, ready: caminho" "$chosen" "$(field folder)"
want "escolhida que sumiu não é recriada" nao "$(exists "$(cygpath -u "$chosen")")"
call look
want "escolhida que sumiu, look: código" 0 $code

broken=('' ' ' '{"folder":' 'nada' '{"folder":5}' '{"folder":"Bridge"}' '{"folder":"\\\\server\\x"}' '{"folder":["C:\\x"]}' '{"folder":""}' '[]' '"C:\\x"' 'null' '5' '[{"folder":"C:\\x"}]')
for text in "${broken[@]}"; do
  put "$text"; call look
  want "arquivo quebrado ‹$text›" 4 $code
done
for text in '{}' '{"folder":null}' $'\xef\xbb\xbf{}'; do
  put "$text"; call look
  want "vale como fábrica ‹$text›: código" 0 $code
  want "vale como fábrica ‹$text›: pasta" "$bridge" "$(field folder)"
done

rm -f "$saved" "$unix_bridge/fica.txt"; rmdir "$unix_bridge"; echo x > "$unix_bridge"
call ready
want "um arquivo no lugar da pasta: código" 6 $code
want "um arquivo no lugar da pasta: caminho" "$bridge" "$(field folder)"
rm -f "$unix_bridge"

home='C:\casa\José da Silva'
mkdir -p "$(cygpath -u "$home")"
encoded=$(sed 's/.*-EncodedCommand \([^;]*\);.*/\1/' ensaio/comando.txt)
printf 'ready\n' | USERPROFILE="$home" powershell -NoProfile -NonInteractive -OutputFormat Text -EncodedCommand "$encoded" > out.txt 2> err.txt
code=$?
want "home com acento e espaço (sem ssh): código" 0 $code
want "home com acento e espaço (sem ssh): caminho" "$home\\Bridge" "$(field folder)"
want "home com acento e espaço (sem ssh): criada" sim "$(exists "$(cygpath -u "$home\\Bridge")")"

echo "erros: $bad"
[ $bad = 0 ]
