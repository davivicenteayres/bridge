#!/usr/bin/env bash
set -euo pipefail
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "ensaio-musl: abre o bridge-host na rede, só corre no CI." >&2; exit 2; }
work=$(mktemp -d "$RUNNER_TEMP/ensaio-musl.XXXXXX")
export XDG_DATA_HOME="$work/data"
mkdir -p "$XDG_DATA_HOME"
mkfifo "$work/open"
exec 9<>"$work/open"
case ${1:-} in
  weigh)
    bad=0
    for round in 1 2 3; do
      for target in "$GNU" "$MUSL"; do
        log="$work/$target.$round.log"
        "$RUNNER_TEMP/$target/bridge-host" --weigh <&9 >"$log" 2>&1 &
        pid=$!
        sleep 30
        before=$(awk '{ print $14 + $15 }' "/proc/$pid/stat")
        sleep 180
        after=$(awk '{ print $14 + $15 }' "/proc/$pid/stat")
        memory=$(awk '/^Vm(HWM|RSS)/ { printf "%s%s ", $1, $2 }' "/proc/$pid/status")
        private=$(awk '/^Private_(Clean|Dirty)/ { kb += $2 } END { print kb }' "/proc/$pid/smaps_rollup")
        kill "$pid"
        wait "$pid" || true
        echo "$target ronda $round: $memory privada:$private KB, CPU $((after - before)) centésimos em 180 s"
        sort "$log" | uniq -c
        grep -q "o servidor da pesagem respondeu" "$log" || { echo "$target não chegou ao servidor" >&2; bad=1; }
      done
    done
    exit "$bad"
    ;;
  elsewhere)
    bad=0
    cp "$RUNNER_TEMP/$MUSL/bridge-host" "$work/"
    chmod 755 "$work" "$work/bridge-host"
    for image in alpine:3 debian:11-slim ubuntu:20.04 ubuntu:26.04 fedora:latest amazonlinux:2; do
      echo "== $image"
      docker run --rm --interactive --user 1000:1000 --env HOME=/tmp --volume "$work/bridge-host:/bridge-host:ro" "$image" \
        sh -c 'ls /etc/ssl/certs/ca-certificates.crt /etc/pki/tls/certs/ca-bundle.crt 2>/dev/null; timeout 25 /bridge-host --weigh; echo "saiu com $?"' \
        <&9 >"$work/said" 2>&1 || true
      cat "$work/said"
      grep -q "saiu com \(124\|143\)" "$work/said" || { echo "$image: não ficou aberto" >&2; bad=1; }
    done
    exit "$bad"
    ;;
  *) echo "uso: ensaio-musl.sh weigh | elsewhere" >&2; exit 2 ;;
esac
