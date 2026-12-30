#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
event=${1:-}
why() {
  echo "$1"
  echo "ci-mac-decide: $2" >&2
  exit 0
}
is_kept() {
  local kept
  [ -n "${MAC_KEEPS:-}" ] || return 0
  kept=$(gh api "repos/$GITHUB_REPOSITORY/actions/caches?key=$MAC_KEEPS&ref=refs/heads/main") || return 0
  jq -e --arg key "$MAC_KEEPS" 'any(.actions_caches[]?; .key == $key)' <<<"$kept" >/dev/null
}
case $event in
  pull_request)
    files=$(git diff --name-only --no-renames "$2...$3") || why true "não consegui ler o que o PR muda: o Mac roda."
    if [ "$("$here/ci-mac-changed.sh" <<<"$files")" = false ]; then
      why false "o PR só muda arquivos que o Mac nunca lê."
    fi
    why true "o PR muda, ou pode mudar, o Mac."
    ;;
  push)
    is_kept || why true "o main ainda não guardou a compilação do bridge-host com estas dependências: ele roda, e os PRs seguintes poupam-na."
    proof=$("$here/ci-mac-proof.sh" "$2") || why true "não há prova de que este conteúdo passou no Mac: ele roda."
    read -r commit run _ <<<"$proof"
    if [ "$commit" = "$2" ]; then
      why false "este conteúdo, idêntico, já passou no Mac no run $run."
    fi
    files=$(git diff --name-only --no-renames "$commit" "$2") || why true "não consegui comparar com o $commit: o Mac roda."
    if [ "$("$here/ci-mac-changed.sh" <<<"$files")" = false ]; then
      why false "desde o ${commit:0:7}, que passou no Mac no run $run, só mudaram arquivos que o Mac nunca lê."
    fi
    why true "desde o ${commit:0:7}, o último que passou no Mac, mudou algo que o Mac lê ou pode ler: ele roda."
    ;;
  workflow_dispatch)
    [ "${REHEARSAL:-}" != true ] || why false "ensaio pedido à mão, sem Mac: não vale pra merge."
    why true "pedido à mão: o Mac roda."
    ;;
  *) why true "evento '$event': o Mac roda." ;;
esac
