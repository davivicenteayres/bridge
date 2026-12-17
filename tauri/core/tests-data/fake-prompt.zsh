#!/bin/zsh -f
zmodload zsh/datetime
marker=$1
mode=$2
yes=$3
stty raw -echo
sel=no
open=0
stops=0
moved=0
bounced=0
row() {
  local mark='  '
  [[ $sel == $1 ]] && mark='\xe2\x9d\xaf '
  [[ $mode == numbered ]] && mark="$mark$2. "
  printf " $mark%s\r\n" $3
}
draw() {
  printf '\033[H\033[2J'
  row no 1 'No, exit'
  row yes 2 $yes
}
draw
[[ $mode == lag ]] && sleep 2.5
while true; do
  key=''
  read -r -k 1 -t 0.1 key
  now=$EPOCHREALTIME
  if (( !open && !bounced )) && [[ ($mode == once || $mode == lag) && $sel == yes ]] && (( now - moved > 0.3 )); then
    bounced=1
    sel=no
    draw
  fi
  case $key in
    $'\033')
      read -r -k 2 rest
      if (( !open )) && [[ $mode != stuck && $rest == '[B' ]]; then
        if [[ $sel == no ]]; then sel=yes; else sel=no; fi
        moved=$now
        draw
      fi ;;
    $'\r'|$'\n')
      (( open )) && continue
      [[ $sel == yes ]] || exit 1
      print -n yes > $marker
      open=1
      printf '\033[H\033[2J'
      if [[ $mode == chain ]]; then
        printf ' \xe2\x9d\xaf No, exit\r\n   Yes, I trust this folder\r\n'
      else
        printf '\xe2\x9d\xaf Try "refactor"\r\n'
      fi ;;
    $'\003')
      (( ++stops >= 2 )) && exit 0 ;;
  esac
done
