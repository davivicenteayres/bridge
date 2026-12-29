. <(sed -n '1,/^\[ -e/p' ensaio/assento.sh | sed '$d')
mkdir -p "$kiwi"
ask() { call "{\"op\":\"alias\",\"room\":\"$1\",\"alias\":\"$2\"}"; }
ask sala1 team; want "sem config.json: código" 3 $code
printf '%s' '{"channels":{"equipe":{"roomId":"sala1","code":"c1","keys":{"1":"SEGREDO"}},"team":{"roomId":"sala2","code":"c2"},"Team":{"roomId":"sala3"},"quebrado":7},"bindings":{"C:\\x":[],"c:\\x":[]}}' > "$kiwi/config.json"
ask sala1 team; want "sala com outro apelido: código" 0 $code; want "sala com outro apelido" "known=equipe" "$said"
ask sala2 team; want "sala com o mesmo apelido" "known=team" "$said"
ask sala3 team; want "maiúscula é outro canal" "known=Team" "$said"
ask SALA1 livre; want "sala não ignora maiúscula: código" 3 $code
ask sala9 team; want "apelido de outra sala: código" 0 $code; want "apelido de outra sala" "taken=sala2" "$said"
ask sala9 quebrado; want "entrada quebrada" "taken=?" "$said"
ask sala9 livre; want "apelido livre: código" 3 $code
call '{"op":"channel","alias":"equipe"}'; want "o pedido antigo segue igual" "$(printf 'code=c1\nroom=sala1')" "$said"
printf '%s' '{"channels":' > "$kiwi/config.json"
ask sala1 team; want "config ilegível: código" 6 $code
grep -q SEGREDO out.txt err.txt && { echo "ERRO  a chave vazou"; bad=1; }
echo "erros: $bad"; [ $bad = 0 ]
