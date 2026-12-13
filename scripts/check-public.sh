#!/bin/bash
set -uo pipefail

usage() {
    cat >&2 <<'EOF'
uso: PUBLIC_GUARD_PATTERNS=... scripts/check-public.sh [BASE] [HEAD]

Confere a árvore de HEAD (linhas, nomes de arquivo, bytes de binários e o
texto das imagens) e, com BASE, cada commit de BASE..HEAD (linhas que
entram, arquivos novos ou mudados, nomes, mensagem e autor). Só mostra
arquivo, linha e commit; um caminho que tem a palavra sai mascarado.
Saída: 0 limpo, 1 achados, 2 não deu pra conferir.
EOF
    exit 2
}

case "${1:-}" in -h | --help) usage ;; esac
pattern="${PUBLIC_GUARD_PATTERNS:-}"
base="${1:-}"
head="${2:-HEAD}"
here="$(cd "$(dirname "$0")" && pwd)"

if [ -z "$pattern" ]; then
    echo "check-public: a lista de palavras não chegou (segredo PUBLIC_GUARD_PATTERNS ausente, ou PR de fork). Nada foi conferido." >&2
    exit 2
fi
printf 'x\n' | grep -iE -- "$pattern" >/dev/null 2>&1
grep_status=$?
printf '\n' | PATTERN="$pattern" awk 'BEGIN { pat = tolower(ENVIRON["PATTERN"]) } { if ($0 ~ pat) exit 3 }' 2>/dev/null
awk_status=$?
if [ "$grep_status" -gt 1 ] || [ "$awk_status" -ne 0 ] || printf '\n' | grep -qiE -- "$pattern" 2>/dev/null; then
    echo "check-public: a lista de palavras não é uma expressão válida (ERE sem \\b) ou casa com texto vazio; corrija o segredo." >&2
    exit 2
fi

top="$(git rev-parse --show-toplevel 2>/dev/null)" || { echo "check-public: fora de um repo git" >&2; exit 2; }
cd "$top" || exit 2
git rev-parse --verify --quiet "$head^{commit}" >/dev/null || { echo "check-public: commit $head não existe" >&2; exit 2; }
case "$base" in
    "" | 0000000000000000000000000000000000000000) base="" ;;
    *) git rev-parse --verify --quiet "$base^{commit}" >/dev/null || { echo "check-public: commit $base não existe" >&2; exit 2; } ;;
esac

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/seen"

found=0
hit() {
    echo "  - $1"
    found=$((found + 1))
}

matches() {
    LC_ALL=C grep -aqiE -- "$pattern"
}

show() {
    local part out="" rest="$1"
    if ! printf '%s\n' "$1" | matches; then
        printf '%s' "$1"
        return
    fi
    while :; do
        part="${rest%%/*}"
        if printf '%s\n' "$part" | matches; then
            part="$(printf '%s' "$part" | tr -c '.\n' '*')"
        fi
        out="$out$part"
        [ "$rest" = "${rest#*/}" ] && break
        rest="${rest#*/}"
        out="$out/"
    done
    if printf '%s\n' "$out" | matches; then
        printf '%s' "$1" | tr -c '/.\n' '*'
    else
        printf '%s' "$out"
    fi
}

ocr=""
ocr_tried=0
read_image() {
    if [ "$ocr_tried" -eq 0 ]; then
        ocr_tried=1
        if [ "$(uname)" = Darwin ] && swiftc -O "$here/ocr.swift" -o "$work/ocr" 2>"$work/ocr.log"; then
            ocr="$work/ocr"
        fi
    fi
    [ -n "$ocr" ] || return 2
    "$ocr" "$1" 2>/dev/null
}

check_blob() {
    local blob="$1" where="$2" file="$work/blob" kind
    [ -e "$work/seen/$blob" ] && { [ -s "$work/seen/$blob" ] && hit "$where ($(cat "$work/seen/$blob"))"; return 0; }
    : >"$work/seen/$blob"
    git cat-file blob "$blob" >"$file" 2>/dev/null || { hit "$where (não deu pra ler o arquivo)"; return 0; }
    [ -s "$file" ] || return 0
    LC_ALL=C grep -qI '' "$file" && return 0
    if matches <"$file"; then
        echo "nos bytes de um arquivo binário" >"$work/seen/$blob"
    else
        kind="$(file --mime-type -b "$file" 2>/dev/null)"
        case "$kind" in
            image/* | application/pdf)
                read_image "$file" >"$work/text"
                case $? in
                    0) matches <"$work/text" && echo "no texto da imagem" >"$work/seen/$blob" ;;
                    2) echo "não deu pra ler o texto da imagem: OCR só no macOS" >"$work/seen/$blob" ;;
                    *) echo "o OCR não abriu a imagem" >"$work/seen/$blob" ;;
                esac
                ;;
        esac
    fi
    [ -s "$work/seen/$blob" ] && hit "$where ($(cat "$work/seen/$blob"))"
    return 0
}

echo "Arquivos de $(git rev-parse --short "$head")"
text_hits="$(git grep -IinE -e "$pattern" "$head" -- ':/' 2>/dev/null)"
status=$?
if [ "$status" -gt 1 ]; then
    echo "check-public: o git grep falhou ($status); nada pode ser dado como limpo." >&2
    exit 2
fi
while IFS= read -r spot; do
    [ -n "$spot" ] || continue
    rest="${spot#*:}"
    path="${rest%%:*}"
    rest="${rest#*:}"
    hit "$(show "$path"):${rest%%:*}"
done <<<"$text_hits"
while IFS=$'\t' read -r meta path; do
    [ -n "$path" ] || continue
    printf '%s\n' "$path" | matches && hit "nome de arquivo: $(show "$path")"
    set -- $meta
    [ "$2" = blob ] && check_blob "$3" "$(show "$path")"
done < <(git ls-tree -r "$head")

if [ -n "$base" ]; then
    echo "Commits de $(git rev-parse --short "$base")..$(git rev-parse --short "$head")"
    for sha in $(git rev-list "$base..$head"); do
        short="$(git rev-parse --short "$sha")"
        git log -1 --format='%B' "$sha" | matches && hit "mensagem do commit $short"
        git log -1 --format='%an%n%ae%n%cn%n%ce' "$sha" | matches && hit "autor do commit $short"
        while IFS=$'\t' read -r path line; do
            [ -n "$path" ] && hit "commit $short: $(show "$path"):$line"
        done < <(git show --format= --diff-merges=first-parent --unified=0 --no-color --no-ext-diff --no-renames "$sha" | PATTERN="$pattern" LC_ALL=C awk '
            BEGIN { pat = tolower(ENVIRON["PATTERN"]) }
            /^diff --git / { header = 1; next }
            header && /^\+\+\+ / { file = substr($0, 7); next }
            /^@@ / { header = 0; split($3, at, ","); line = substr(at[1], 2) + 0; next }
            header { next }
            /^\+/ { if (tolower(substr($0, 2)) ~ pat) print file "\t" line; line++; next }
        ')
        while IFS=$'\t' read -r meta path; do
            [ -n "$path" ] || continue
            set -- $meta
            printf '%s\n' "$path" | matches && hit "commit $short: nome de arquivo: $(show "$path")"
            case "$2" in 160000) continue ;; esac
            check_blob "$4" "commit $short: $(show "$path")"
        done < <(git diff-tree -r --no-commit-id --no-renames --diff-filter=AMT --diff-merges=first-parent --root "$sha")
    done
fi

if [ "$found" -gt 0 ]; then
    echo "check-public: $found achado(s). O texto não aparece aqui porque o log é público; abra o arquivo na linha indicada." >&2
    exit 1
fi
echo "check-public: limpo"
