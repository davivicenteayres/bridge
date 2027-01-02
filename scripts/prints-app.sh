#!/usr/bin/env bash
set -euo pipefail
whole=
cd "$(dirname "$0")/.."
part=${1:-all}
only_names=${2:-}
case $part in
  all | pairs | rest) ;;
  *) echo "prints-app: uso: prints-app.sh [all|pairs|rest] [names]" >&2; exit 2 ;;
esac
app="build/app.noindex/Bridge.app"
bin="$app/Contents/MacOS/KiwiBridge"
shots="build/prints"
language=${PRINTS_LANGUAGE:-pt}
case $language in
  pt) ;;
  en) shots="build/prints-en" ;;
  *) echo "prints-app: PRINTS_LANGUAGE é pt ou en, e veio '$language'." >&2; exit 2 ;;
esac
larger=${PRINTS_TEXT_SIZE:-}
case $larger in
  "") ;;
  maximo) shots+="-maximo" ;;
  *) echo "prints-app: PRINTS_TEXT_SIZE é maximo ou nada, e veio '$larger'." >&2; exit 2 ;;
esac
planted="Esquecer este computador para sempre, sem deixar nada guardado"
wrong=
pale=
measures=
[ "$part$language$larger" != restpt ] || measures=yes
taken=
sha=${SMOKE_SHA:-$(git rev-parse HEAD)}
if ! [[ $sha =~ ^[0-9a-f]{7,40}$ ]]; then
  echo "prints-app: SMOKE_SHA devia ser um sha do git, e é '$sha'." >&2
  exit 1
fi
sha=${sha:0:7}
if [ -z "$only_names" ] && [ ! -x "$bin" ]; then
  echo "prints-app: não achei $bin. Monte antes: scripts/build-app.sh release" >&2
  exit 1
fi
in_pairs() {
  [[ $1 =~ ^bridge-mac-((agents|bridge|presets|history|settings|appearance)-(light|dark)|agents-dark-(nocturne-rose|cathode-amber|ember-hollow)|agents-light-(sunlit-parchment|silver-point-light)|settings-dark-nocturne-rose|first-(login-light|login-dark|pairing-dark|agent-light|welcome-dark|welcome-dark-maximo))-[0-9a-f]{7}\.png$ ]]
}
log=
tools=
pid=
if [ -z "$only_names" ]; then
  rm -rf "$shots"
  mkdir -p "$shots"
  log=$(mktemp -t kiwibridge-prints)
  tools=$(mktemp -d -t kiwibridge-prints-tools)
  trap 'if [ -n "$pid" ]; then kill -9 "$pid" 2>/dev/null || true; fi; rm -f "$log"; rm -rf "$tools"; [ -n "$whole" ] || exit 1' EXIT
  swiftc -O scripts/window-fits.swift -o "$tools/window-fits"
  swiftc -O scripts/open-list.swift -o "$tools/open-list"
  swiftc -O scripts/choose-photo.swift -o "$tools/choose-photo"
  swiftc -O scripts/read-window.swift -o "$tools/read-window"
  swiftc -O scripts/read-picture.swift -o "$tools/read-picture"
  cp Resources/AppIcon-flat.png "$tools/photo.png"
  if [ -n "$measures" ]; then
    swiftc -O scripts/measure-button.swift -o "$tools/measure-button"
    if said=$("$tools/measure-button" scripts/pale-button.png "Juntar computador") || [[ $said != *"abaixo de 4.5"* ]]; then
      echo "prints-app: dei à medida um botão que não se lê, e ela não o apanhou. Disse: $said" >&2
      exit 1
    fi
  fi
fi
list=
photo=
button=
says() {
  "$tools/read-window" "$pid" 2>&1 >"$1.txt" || return 1
  "$tools/read-picture" "$1" ${2:+"$2"} 2>&1 >"$1.cut.txt" || return 1
  python3 scripts/find-portuguese.py "$name" "$1.txt" "$1.cut.txt" 2>&1
}
counterproof() {
  swiftc -O scripts/press.swift -o "$tools/press"
  "$tools/press" "$pid" type Name "$planted"
  plant="$shots/counterproof.png"
  screencapture -x "$plant"
  if caught=$(says "$plant" "$planted") || [[ $caught != *"'$planted' tem palavras em português"* || $caught != *"'$planted' está cortado"* ]]; then
    echo "prints-app: pus '$planted' no nome de um preset e, cortada, na imagem, e a prova não apanhou as duas coisas. Disse: $caught" >&2
    wrong+="contraprova "
    return 0
  fi
  if caught=$(says "$tools/photo.png") || [[ $caught != *"assim não provo nada"* ]]; then
    echo "prints-app: dei à prova uma imagem sem texto, e ela não disse que não a conseguiu ler. Disse: $caught" >&2
    wrong+="contraprova-da-imagem "
    return 0
  fi
  echo "prints-app: a frase em português posta de propósito foi apanhada, e cortada também; e uma imagem sem texto não passa."
}
system_speaks() {
  open -n "$app" --args --demo --section agents --demo-light --demo-language pt
  pid=
  speaks=
  for ((i = 0; i < 100; i++)); do
    pid=$(pgrep -n -f "$bin.*--demo-language pt$" || true)
    [ -z "$pid" ] || "$tools/read-window" "$pid" >"$shots/system-pt.txt" 2>/dev/null || true
    if grep -qx "Editar" "$shots/system-pt.txt" 2>/dev/null; then speaks=1 && break; fi
    sleep 0.2
  done
  [ -z "$pid" ] || kill "$pid"
  if [ -z "$speaks" ]; then
    echo "prints-app: com a Bridge em português num macOS em inglês, os menus deviam estar em português." >&2
    wrong+="menus-em-português "
  else
    echo "prints-app: com a Bridge em português num macOS em inglês, os menus estão em português."
  fi
}
shoot() {
  section=$1
  theme=$2
  name=$3
  shift 3
  case $part in
    pairs) in_pairs "$name" || return 0 ;;
    rest) ! in_pairs "$name" || return 0 ;;
  esac
  if [ -n "$larger" ]; then
    key="|$section $* $list$photo|"
    [[ $* != *--demo-color-theme* && $* != *--demo-text-size* && $taken != *"$key"* ]] || return 0
    taken+=$key
    set -- "$@" --demo-text-size "$larger"
  fi
  if [ -n "$only_names" ]; then
    echo "$name"
    return 0
  fi
  [ "$language" = pt ] || set -- "$@" --demo-language "$language"
  extra=${*:+ $*}
  open -n --stdout "$log" --stderr "$log" "$app" --args --demo --section "$section" "--demo-$theme" "$@"
  pid=
  for ((i = 0; i < 50; i++)); do
    pid=$(pgrep -n -f "Contents/MacOS/KiwiBridge --demo --section $section --demo-$theme$extra" || true)
    [ -n "$pid" ] && break
    sleep 0.1
  done
  if [ -z "$pid" ]; then
    echo "prints-app: o app não abriu na aba $section ($theme$extra) em 5 s. O que ele escreveu:" >&2
    cat "$log" >&2
    exit 1
  fi
  sleep "${SHOT_WAIT:-5}"
  if ! kill -0 "$pid" 2>/dev/null; then
    echo "prints-app: o app fechou sozinho na aba $section ($theme$extra). O que ele escreveu:" >&2
    cat "$log" >&2
    exit 1
  fi
  front=$(lsappinfo info -only pid "$(lsappinfo front)" | tr -dc '0-9')
  if [ "$front" != "$pid" ]; then
    echo "prints-app: na aba $section ($theme$extra), a Bridge (pid $pid) devia ser o app da frente, e é o pid ${front:-nenhum}. Atrás, o macOS apaga os controles da janela." >&2
    exit 1
  fi
  if ! fits=$("$tools/window-fits" "$pid" 2>&1); then
    echo "prints-app: na aba $section ($theme$extra), $fits O print sairia cortado." >&2
    exit 1
  fi
  if [[ $extra == *--demo-narrow* && $fits != *", 900×"* ]]; then
    echo "prints-app: com --demo-narrow, a janela devia ter 900 de largura, e $fits" >&2
    exit 1
  fi
  if [ -n "$list" ] && ! "$tools/open-list" "$pid" "$list"; then
    echo "prints-app: na aba $section ($theme$extra), a lista que começa com '$list' devia abrir com um clique." >&2
    exit 1
  fi
  if [ -n "$photo" ] && ! "$tools/choose-photo" "$pid" "$photo"; then
    screencapture -x "$shots/failed-$name" || true
    echo "prints-app: na aba $section ($theme$extra), a foto escolhida devia aparecer no Perfil." >&2
    exit 1
  fi
  shot="$shots/$name"
  if ! screencapture -x "$shot" || [ ! -s "$shot" ]; then
    echo "prints-app: o screencapture não gravou $shot (falta a permissão de gravar a tela no runner?)." >&2
    exit 1
  fi
  if [ -n "$button" ] && [ -n "$measures" ]; then
    "$tools/measure-button" "$shot" "$button" || pale+="$name "
  fi
  if [ "$language" = en ]; then
    said=$(says "$shot") || { wrong+="$name "; echo "$said" >&2; }
    [ "$name" != "bridge-mac-presets-light-$sha.png" ] || counterproof
  fi
  kill "$pid"
  for ((i = 0; i < 50; i++)); do
    kill -0 "$pid" 2>/dev/null || break
    sleep 0.1
  done
  kill -9 "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  pid=
}

for theme in light dark; do
  for section in agents bridge presets history settings; do
    shoot "$section" "$theme" "bridge-mac-$section-$theme-$sha.png"
  done
done
shoot agents dark "bridge-mac-agents-dark-channels-dark-$sha.png" --demo-color-theme channels-dark
shoot agents light "bridge-mac-agents-light-channels-light-$sha.png" --demo-color-theme channels-light
shoot agents dark "bridge-mac-agents-dark-nocturne-rose-$sha.png" --demo-color-theme nocturne-rose
shoot agents light "bridge-mac-agents-light-sunlit-parchment-$sha.png" --demo-color-theme sunlit-parchment
shoot agents dark "bridge-mac-agents-dark-cathode-amber-$sha.png" --demo-color-theme cathode-amber --demo-failed
shoot agents dark "bridge-mac-agents-dark-ember-hollow-$sha.png" --demo-color-theme ember-hollow --demo-failed
shoot agents light "bridge-mac-agents-light-silver-point-light-$sha.png" --demo-color-theme silver-point-light --demo-failed
shoot bridge light "bridge-mac-bridge-files-stay-$sha.png" --demo-default-folder
for theme in light dark; do
  shoot bridge "$theme" "bridge-mac-bridge-shared-folder-$theme-$sha.png" --demo-shared-folder
done
shoot bridge light "bridge-mac-bridge-shared-folder-touchid-$sha.png" --demo-shared-folder --demo-bring --demo-bring-ask
SHOT_WAIT=25 shoot bridge light "bridge-mac-bridge-shared-folder-send-$sha.png" --demo-bring --demo-send-ask
for theme in light dark; do
  SHOT_WAIT=15 shoot bridge "$theme" "bridge-mac-bridge-some-came-$theme-$sha.png" --demo-bring --demo-fail
done
for theme in light dark; do
  shoot bridge "$theme" "bridge-mac-computer-$theme-$sha.png" --demo-computer
  shoot bridge "$theme" "bridge-mac-computer-silent-$theme-$sha.png" --demo-computer --demo-computer-silent
done
shoot bridge light "bridge-mac-computer-moving-$sha.png" --demo-computer --demo-computer-moving
for form in open bring send; do
  shoot bridge light "bridge-mac-computer-$form-$sha.png" --demo-computer --demo-computer-form "$form"
done
for word in hub hubOther hubFull hubThree hubFive hubForget hubOne hubAway hubCut hubForgot hubStuck hubStuckAll hubBig hubBox hubNoClaude hubNobody hubOpens hubHomeForget hubHomeOff hubStopped hubAwake hubUsed startAgain startAgainAll startAgainServer; do
  shoot bridge dark "bridge-mac-computer-$word-$sha.png" --demo-computer "$word" --demo-narrow
done
for theme in light dark; do
  for section in agents bridge; do
    [ "$section" = agents ] || button="Juntar computador"
    shoot "$section" "$theme" "bridge-mac-new-$section-$theme-$sha.png" --demo-computer hubNew --demo-narrow
    button=
  done
done
for section in agents bridge; do
  shoot "$section" dark "bridge-mac-new-$section-dark-en-$sha.png" --demo-computer hubNew --demo-narrow --demo-language en
done
shoot bridge dark "bridge-mac-computer-orders-$sha.png" --demo-computer hubOrders --demo-narrow
shoot bridge dark "bridge-mac-computer-hubOne-account-$sha.png" --demo-computer hubOne --demo-narrow --demo-scroll-to account
shoot bridge light "bridge-mac-computer-hubFull-light-$sha.png" --demo-computer hubFull --demo-narrow
for word in joinNumbers joinConfirm joinTheirs joinDone joinWrong joinUnsure joinVouch vouch vouchWrong; do
  shoot bridge dark "bridge-mac-computer-$word-$sha.png" --demo-computer "$word" --demo-narrow
done
for word in joinNumbers joinWrong; do
  shoot bridge light "bridge-mac-computer-$word-light-$sha.png" --demo-computer "$word" --demo-narrow
done
SHOT_WAIT=1 shoot bridge dark "bridge-mac-computer-join-$sha.png" --demo-computer join --demo-narrow
SHOT_WAIT=40 shoot bridge light "bridge-mac-computer-hub-send-$sha.png" --demo-computer hubFull --demo-narrow --demo-bring
SHOT_WAIT=40 shoot bridge dark "bridge-mac-computer-hub-send-maximo-$sha.png" --demo-computer hubFull --demo-narrow --demo-bring --demo-text-size maximo
for word in profile profileMarked profileElsewhere profileBlocked profileDelete profileRemoved profileSwitch profilePhoto profileAway enter enterGithub enterOther enterSwitched; do
  shoot profile dark "bridge-mac-computer-$word-$sha.png" --demo-computer "$word" --demo-narrow
done
photo="$tools/photo.png"
shoot profile light "bridge-mac-photo-chosen-$sha.png" --demo-computer profile --demo-narrow
photo=
for word in profile profileMarked; do
  [ "$word" = profile ] || button="Não apagar"
  shoot profile light "bridge-mac-computer-$word-light-$sha.png" --demo-computer "$word" --demo-narrow
  button=
done
shoot profile light "bridge-mac-computer-profile-maximo-$sha.png" --demo-computer profile --demo-narrow --demo-text-size maximo
shoot bridge light "bridge-mac-bridge-names-$sha.png" --demo-names
shoot agents light "bridge-mac-agents-light-ready-$sha.png" --demo-ready
for theme in light dark; do
  shoot agents "$theme" "bridge-mac-agents-$theme-left-$sha.png" --demo-left
done
shoot agents light "bridge-mac-agents-message-$sha.png" --demo-message web-server-exp
shoot agents light "bridge-mac-agents-narrow-$sha.png" --demo-narrow
shoot settings light "bridge-mac-default-folder-$sha.png" --demo-scroll-to default-folder
for theme in light dark; do
  shoot settings "$theme" "bridge-mac-erase-$theme-$sha.png" --demo-scroll-to erase
  button="Apagar"
  shoot settings "$theme" "bridge-mac-erase-ask-$theme-$sha.png" --demo-scroll-to erase --demo-erase
  button=
done
list="Pasta padrão"
[ "$language" = pt ] || list="Default folder"
for computer in mac windows; do
  shoot agents light "bridge-mac-new-agent-$computer-$sha.png" --demo-new-agent "$computer"
done
list=
shoot presets light "bridge-mac-presets-leave-$sha.png" --demo-leave-presets
for size in padrao maximo; do
  shoot presets light "bridge-mac-presets-narrow-$size-$sha.png" --demo-narrow --demo-text-size "$size"
  shoot presets light "bridge-mac-presets-reading-locked-$size-$sha.png" --demo-narrow --demo-text-size "$size" --demo-scroll-to permissions
  for reads in off on; do
    shoot presets light "bridge-mac-presets-reading-$reads-$size-$sha.png" --demo-narrow --demo-text-size "$size" --demo-reading "$reads" --demo-scroll-to permissions
  done
done
shoot settings dark "bridge-mac-settings-dark-nocturne-rose-$sha.png" --demo-color-theme nocturne-rose --demo-scroll-to appearance-dark
shoot settings dark "bridge-mac-appearance-dark-$sha.png" --demo-scroll-to appearance-dark
shoot settings light "bridge-mac-appearance-light-$sha.png" --demo-scroll-to appearance-light
for section in agents bridge presets; do
  for theme in light dark; do
    shoot "$section" "$theme" "bridge-mac-$section-$theme-maximo-$sha.png" --demo-text-size maximo
  done
done
for theme in light dark; do
  shoot agents "$theme" "bridge-mac-first-login-$theme-$sha.png" --demo-first-open login --demo-first-open-at 7
done
shoot agents dark "bridge-mac-first-pairing-dark-$sha.png" --demo-first-open film --demo-first-open-at 5.5
shoot agents light "bridge-mac-first-agent-light-$sha.png" --demo-first-open film --demo-first-open-at 17
shoot agents dark "bridge-mac-first-welcome-dark-$sha.png" --demo-first-open film --demo-first-open-at 24
shoot agents dark "bridge-mac-first-login-reduzido-$sha.png" --demo-motion reduzido --demo-first-open login --demo-first-open-at 7
for at in 5.5 17 24; do
  shoot agents dark "bridge-mac-first-film-$at-reduzido-$sha.png" --demo-motion reduzido --demo-first-open film --demo-first-open-at "$at"
done
for word in joinNumbers joinConfirm joinDone; do
  shoot bridge dark "bridge-mac-computer-$word-reduzido-$sha.png" --demo-motion reduzido --demo-computer "$word" --demo-narrow
done
shoot agents dark "bridge-mac-first-welcome-dark-maximo-$sha.png" --demo-narrow --demo-text-size maximo --demo-first-open film --demo-first-open-at 24
[ -z "$only_names" ] || exit 0
[ "$language" = pt ] || system_speaks
if [ -n "$wrong" ]; then
  echo "prints-app: em inglês, a demonstração do Mac ainda mostra português ou texto cortado, ou a contraprova falhou, em: $wrong" >&2
  exit 1
fi
if [ -n "$pale" ]; then
  echo "prints-app: há botões cujas letras não se leem, em: $pale" >&2
  exit 1
fi
echo "prints-app: $(find "$shots" -name "*.png" | wc -l | tr -d ' ') prints da Bridge do Mac em $shots ($part), no macOS $(sw_vers -productVersion)."
whole=yes
