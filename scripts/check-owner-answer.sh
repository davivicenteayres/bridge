#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mark="bridge-owner-answer-imitated"
shipped="${1:-build/app.noindex/Bridge.app}"
asks="Sources/KiwiBridge/OwnerChecks.swift"
fail() {
  echo "check-owner-answer: $1" >&2
  exit 1
}
[ -x "$shipped/Contents/MacOS/KiwiBridge" ] || fail "não achei $shipped. Monte antes: scripts/build-app.sh release"
part() { sed -n "/^struct $1/,/^}/p" "$asks"; }
says_yes() { grep -F '.approved' <<<"$1" || true; }
says=$(says_yes "$(part MacOwnerCheck)")
[ "$(grep -c . <<<"$says")" = 1 ] && grep -qF 'try await context.evaluatePolicy(policy, localizedReason: reason) ? .approved : .failed' <<<"$says" ||
  fail "em $asks, só a resposta do macOS pode dizer que a pessoa aceitou, e está assim: $says"
part MacOwnerCheck | grep -qxF '    func confirm(reason: String) async -> OwnerAnswer { await Self.ask(.deviceOwnerAuthentication, reason) }' ||
  fail "em $asks, trazer, levar e apagar a conta têm de pedir a digital ou a senha ao macOS."
finger=$(part FingerFirstCheck)
[ -n "$finger" ] && [ -z "$(says_yes "$finger")" ] && grep -qxF '    var ask: @Sendable (LAPolicy, String) async -> OwnerAnswer = MacOwnerCheck.ask' <<<"$finger" ||
  fail "em $asks, aceitar o Windows tem de passar pela mesma pergunta ao macOS."
for goes in 'ownerCheck = demo ? DemoOwnerCheck.fromArguments : MacOwnerCheck()' 'pairingCheck = demo ? YesOwnerCheck() : FingerFirstCheck()'; do
  grep -qxF "        $goes" Sources/KiwiBridge/AppModel.swift || fail "fora da demonstração, a app tem de perguntar ao macOS. Falta: $goes"
done
! grep -raqF "$mark" "$shipped" || fail "a resposta imitada das provas está em $shipped"
echo "check-owner-answer: só o macOS responde pela pessoa, e a resposta imitada das provas não está no app."
