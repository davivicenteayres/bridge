#!/bin/zsh -f
[[ -t 0 && -t 1 ]] || exit 9
print -rn -- "$3" > "$1"
case $2 in
  sent)
    print "Sent your prompt to the background session (4c86d518); opening it…"
    exec /bin/sleep 60
    ;;
  other)
    print "Sent your prompt to the background session (00000000); opening it…"
    exec /bin/sleep 60
    ;;
  question)
    print "Your prompt was not sent to it: it is waiting on your answer to a"
    print "question."
    exit 1
    ;;
  hang)
    print "carregando"
    exec /bin/sleep 60
    ;;
esac
