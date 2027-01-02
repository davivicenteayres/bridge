#!/usr/bin/env bash
set -euo pipefail
folder=$1 count=$2
shift 2
sets=("${@:1:count}")
shift "$count"
printf -v where '%q' "$folder"
printf -v line '%q ' env ${sets[@]+"${sets[@]}"} "$@"
exec ssh -q -S /run/kb-mac/line -o ControlMaster=no mac "cd $where && exec $line"
