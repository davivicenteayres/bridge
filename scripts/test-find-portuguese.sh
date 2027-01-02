#!/usr/bin/env bash
set -euo pipefail
whole=
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "${work:?}"; [ -n "$whole" ] || exit 1' EXIT
broken=0
filler=$'Agents\nLink\nPresets\nHistory\nSettings\nAdd folder…\n'
check() {
  local wants=$1 what=$2 seen=$3 cut=${4:-}
  printf '%s%s\n' "$filler" "$seen" >"$work/seen.txt"
  printf '%b' "$cut" >"$work/cut.txt"
  local said
  if said=$(python3 scripts/find-portuguese.py tela "$work/seen.txt" "$work/cut.txt" 2>&1); then said="nada"; fi
  [[ $said == *"$wants"* ]] || { echo "  - $what: devia dizer '$wants' e disse '$said'" >&2; broken=$((broken + 1)); }
}
check nada "uma tela em inglês passa" "Erase Bridge's data on this computer"
check nada "o nome da língua pode ficar em português" "Português"
check nada "nomes que são iguais nas duas" "Mac"
check nada "o nome da língua colado a outros botões" "LanguageSystemPortuguêsEnglish"
check "tem palavras em português: trabalho" "um nome desses não esconde o resto" "Mac do trabalho"
check "tem palavras em português: computador, esquecer" "uma frase em português" "Esquecer computador"
check "tem palavras em português: hoje" "uma palavra solta, em minúsculas e sem acento" "hoje"
check "tem letras do português" "uma palavra com acento que o app não conhece" "maçã"
check "'Pause all' está cortado: não cabe na largura · DIV" "o que a página diz que está cortado" "Pause all" 'Pause all\tnão cabe na largura\tDIV\n'
check "'Pause all the agents' está cortado" "as reticências que o macOS pôs" "Pause all the agents" 'Pause all th...\n'
check "'Pause all the agents' está cortado" "as reticências a meio" "Pause all the agents" 'Pause…agents\n'
check "'Pause all the agents' está cortado" "de dois textos que começam igual, o mais curto" $'Pause all the agents, 3 running\nPause all the agents' 'Pause all th...\n'
check nada "as reticências que são do texto" "Pause all" 'Add folder...\n'
check nada "dois botões com reticências do texto, lidos numa linha só" "Forget" 'Add folder... Forget\n'
check nada "o nome que a pessoa deu a um agente, encurtado ao meio" $'side-project-b1\nweb-server-rev' 'side...ct-b1 web..r-rev\n'
check "'Pause all' está cortado" "um botão cortado ao lado de um nome encurtado" $'side-project-b1\nPause all' 'side...ct-b1 Pause a...\n'
check nada "o ponto final ao lado de um ponto do desenho" "Agents" 'No agents running..\n'
check nada "uma letra só, à beira de uma folha que tapa o resto" "Left" 'L...\n'
check nada "uma letra que a leitura da imagem confunde" "Pause all" 'Add fo1der…\n'
eval "$(sed -n '/^says() {/,/^}/p' scripts/prints-app.sh)"
tools="$work/tools" pid=1 name=tela
mkdir "$tools"
reader() { printf '#!/usr/bin/env bash\n%s\n' "$2" >"$tools/$1" && chmod +x "$tools/$1"; }
reads() {
  local wants=$1 what=$2 said
  reader read-window "$3"
  reader read-picture "$4"
  if said=$(says "$work/picture"); then said="passou: $said"; fi
  [[ $said == "$wants"* ]] || { echo "  - $what: devia começar por '$wants' e disse '$said'" >&2; broken=$((broken + 1)); }
}
window="printf 'Agents\nLink\nPresets\nHistory\nSettings\n'"
reads "passou" "uma tela lida, sem nada cortado" "$window" "true"
reads "não li a imagem" "uma imagem que não se consegue ler" "$window" "echo 'não li a imagem' >&2; exit 1"
reads "não li a janela" "uma janela que não se consegue ler" "$window; echo 'não li a janela' >&2; exit 1" "true"
python3 scripts/find-portuguese.py --phrases
cp -R Resources/words "$work/words"
python3 - "$work/words/demo.json" <<'PY'
import json, sys
kept = json.load(open(sys.argv[1]))
kept["demoCards"]["folder"]["en"] = kept["demoCards"]["folder"]["pt"]
json.dump(kept, open(sys.argv[1], "w"))
PY
said=$(python3 scripts/find-portuguese.py --phrases "$work/words" 2>&1) && said="nada"
[[ $said == *"o inglês 'Pasta: {folder}' tem palavras em português: pasta"* ]] || { echo "  - uma frase por traduzir nos JSON: disse '$said'" >&2; broken=$((broken + 1)); }
[ "$broken" = 0 ] || { echo "test-find-portuguese: $broken caso(s) errado(s)." >&2; exit 1; }
echo "test-find-portuguese: acusa português, texto cortado e o que não se consegue ler, e deixa passar o que é mesmo inglês."
whole=yes
