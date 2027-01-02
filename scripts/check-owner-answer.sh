#!/usr/bin/env bash
set -euo pipefail
whole=
cd "$(dirname "$0")/.."
trap '[ -n "$whole" ] || exit 1' EXIT
mark="bridge-owner-answer-imitated"
shipped="${1:-build/app.noindex/Bridge.app}"
asks="Sources/KiwiBridge/OwnerChecks.swift"
fail() {
  echo "check-owner-answer: $1" >&2
  exit 1
}
[ -x "$shipped/Contents/MacOS/KiwiBridge" ] || fail "não achei $shipped. Monte antes: scripts/build-app.sh release"
says=$(sed -n '/^struct MacOwnerCheck/,/^}/p' "$asks" | grep -F '.approved' || true)
[ "$(grep -c . <<<"$says")" = 1 ] && grep -qF 'try await context.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: reason) ? .approved : .failed' <<<"$says" ||
  fail "em $asks, só a resposta do macOS pode dizer que a pessoa aceitou, e está assim: $says"
! grep -raqF "$mark" "$shipped" || fail "a resposta imitada das provas está em $shipped"
echo "check-owner-answer: só o macOS responde pela pessoa, e a resposta imitada das provas não está no app."
whole=yes
