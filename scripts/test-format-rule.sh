#!/usr/bin/env bash
set -euo pipefail
whole=
cd "$(dirname "$0")/.."
format=$(sed -n 's/^        run: \(swift format lint .*\)$/\1/p' .github/workflows/ci.yml)
if [ -z "$format" ]; then
  echo "test-format-rule: não achei o passo format no ci.yml." >&2
  exit 1
fi
box=$(mktemp -d)
trap 'rm -rf "$box"; [ -n "$whole" ] || exit 1' EXIT
for kind in tidy messy; do
  mkdir -p "$box/$kind/Sources" "$box/$kind/Tests"
  cp .swift-format "$box/$kind/"
  printf 'let one = 1\n' >"$box/$kind/Sources/One.swift"
  printf 'let one = 1\n' >"$box/$kind/Tests/One.swift"
done
printf 'let  two=2\n' >"$box/messy/Tests/Two.swift"
if ! (cd "$box/tidy" && eval "$format"); then
  echo "test-format-rule: o passo format devia aceitar um arquivo bem formatado." >&2
  exit 1
fi
if (cd "$box/messy" && eval "$format") >/dev/null 2>&1; then
  echo "test-format-rule: o passo format devia recusar um arquivo mal formatado." >&2
  exit 1
fi
echo "test-format-rule: '$format' aceita o arquivo certo e recusa o torto."
whole=yes
