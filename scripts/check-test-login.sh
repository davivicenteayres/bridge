#!/usr/bin/env bash
set -euo pipefail
whole=
cd "$(dirname "$0")/.."
mark="bridge-test-login-never-ships"
fail() {
  echo "check-test-login: $1" >&2
  exit 1
}
case "${1:-}" in
  mac)
    shipped="build/app.noindex/Bridge.app"
    [ -x "$shipped/Contents/MacOS/KiwiBridge" ] || fail "não achei $shipped. Monte antes: scripts/build-app.sh release"
    test_build="$(swift build --show-bin-path)/KiwiBridge"
    [ -f "$test_build" ] || fail "não achei a versão de testes ($test_build). Monte antes: swift build"
    ;;
  windows)
    shipped="tauri/dist"
    [ -f "$shipped/index.html" ] || fail "não achei $shipped. Monte antes: cd tauri; bun run build"
    test_build=$(mktemp -d)
    trap 'rm -rf "$test_build"; [ -n "$whole" ] || exit 1' EXIT
    (cd tauri && NODE_ENV=development bun run build --mode development --outDir "$test_build" --logLevel error)
    ;;
  *) fail "uso: scripts/check-test-login.sh mac|windows" ;;
esac
grep -raqF "$mark" "$test_build" || fail "a versão de testes devia ter a marca do login de teste, e não tem: a procura não prova nada."
if grep -ralF "$mark" "$shipped"; then
  fail "o login de teste entrou na versão que vai pras pessoas, nos arquivos acima."
fi
echo "check-test-login: o login de teste está na versão de testes e não entra na de lançamento ($1)."
whole=yes
