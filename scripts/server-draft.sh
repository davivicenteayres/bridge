#!/usr/bin/env bash
set -euo pipefail
does=${1:-} ref=${2:-} version=${3:-} folder=${4:-}
fail() {
  echo "server-draft: $1" >&2
  exit 1
}
[ "$ref" = refs/heads/main ] || fail "o pacote do servidor só sai do main, e isto é $ref"
[[ $version =~ ^server-[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "a versão escreve-se server-1.0.0"
repo=${GITHUB_REPOSITORY:?}
tags=$(gh api --paginate "repos/$repo/git/matching-refs/tags/$version" --jq '.[].ref') || fail "não consegui ver as versões que há"
if grep -qxF "refs/tags/$version" <<<"$tags"; then fail "a versão $version já existe"; fi
case $does in
  allowed) echo "server-draft: $version pode ser montada." ;;
  draft)
    drafts=$(gh api --paginate "repos/$repo/releases" --jq '.[].tag_name') || fail "não consegui ver os rascunhos que há"
    if grep -qxF "$version" <<<"$drafts"; then fail "já há um rascunho da $version"; fi
    cd "$folder"
    sha256sum -c bridge-servidor.tar.gz.sha256
    sum=$(sha256sum bridge-servidor.tar.gz)
    sum=${sum%% *}
    printf 'O pacote do servidor da Bridge, para Ubuntu 24.04 e 26.04 em x86.\n\nComo instalar e atualizar: https://github.com/%s/blob/%s/docs/servidor.md\n\nVersão: `%s`\nSoma: `%s`\n' \
      "$repo" "${GITHUB_SHA:?}" "$version" "$sum" >notes.md
    gh release create "$version" bridge-servidor.tar.gz bridge-servidor.tar.gz.sha256 \
      -R "$repo" --draft --latest=false --target "$GITHUB_SHA" --title "Servidor da Bridge ${version#server-}" --notes-file notes.md
    ;;
  *) fail "diz allowed ou draft" ;;
esac
