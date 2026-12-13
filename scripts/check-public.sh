#!/bin/bash
set -uo pipefail

usage() {
    echo "uso: PUBLIC_GUARD_PATTERNS=... scripts/check-public.sh [BASE] [HEAD]" >&2
    exit 2
}

[ "${1:-}" = "-h" ] && usage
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
git rev-parse --verify --quiet "$head^{commit}" >/dev/null || { echo "check-public: commit $head não existe" >&2; exit 2; }
case "$base" in
    "" | 0000000000000000000000000000000000000000) base="" ;;
    *) git rev-parse --verify --quiet "$base^{commit}" >/dev/null || { echo "check-public: commit $base não existe" >&2; exit 2; } ;;
esac

found=0
hit() {
    echo "  - $1"
    found=$((found + 1))
}

matches() {
    LC_ALL=C grep -aqiE -- "$pattern"
}

search() {
    local out status
    out="$(git grep "$@" -E -e "$pattern" "$head" -- . 2>/dev/null)"
    status=$?
    if [ "$status" -gt 1 ]; then
        echo "check-public: o git grep falhou ($status); nada pode ser dado como limpo." >&2
        exit 2
    fi
    [ -n "$out" ] && printf '%s\n' "$out"
    return 0
}

echo "Arquivos de $(git rev-parse --short "$head")"
text_hits="$(search -Iin)" || exit 2
while IFS= read -r spot; do
    [ -n "$spot" ] && hit "$(printf '%s' "$spot" | cut -d: -f2,3)"
done <<<"$text_hits"
while IFS= read -r name; do
    printf '%s\n' "$name" | matches && hit "nome de arquivo: $(printf '%s' "$name" | tr -c '/.\n' '*')"
done < <(git ls-tree -r --name-only "$head")
any_files="$(search -lai)" || exit 2
text_files="$(search -lIi)" || exit 2
while IFS= read -r path; do
    [ -n "$path" ] && hit "$path (nos bytes de um arquivo binário)"
done < <(comm -23 <(printf '%s\n' "$any_files" | cut -d: -f2- | sort) <(printf '%s\n' "$text_files" | cut -d: -f2- | sort))

ocr=""
images=()
while IFS= read -r path; do
    case "$(printf '%s' "$path" | tr '[:upper:]' '[:lower:]')" in
        *.png | *.jpg | *.jpeg | *.gif | *.heic | *.tif | *.tiff | *.webp | *.pdf | *.bmp) images+=("$path") ;;
    esac
done < <(git ls-tree -r --name-only "$head")

if [ "${#images[@]}" -gt 0 ]; then
    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    if [ "$(uname)" = Darwin ] && swiftc -O "$here/ocr.swift" -o "$work/ocr" 2>"$work/ocr.log"; then
        ocr="$work/ocr"
    fi
    for path in "${images[@]}"; do
        file="$work/image"
        git cat-file -p "$head:$path" >"$file"
        if [ -z "$ocr" ]; then
            hit "$path (não deu pra ler o texto da imagem: OCR só no macOS)"
        elif ! "$ocr" "$file" >"$work/text" 2>/dev/null; then
            hit "$path (o OCR não abriu a imagem)"
        elif matches <"$work/text"; then
            hit "$path (no texto da imagem)"
        fi
    done
fi

if [ -n "$base" ]; then
    echo "Commits de $(git rev-parse --short "$base")..$(git rev-parse --short "$head")"
    for sha in $(git rev-list "$base..$head"); do
        short="$(git rev-parse --short "$sha")"
        git log -1 --format='%B' "$sha" | matches && hit "mensagem do commit $short"
        git log -1 --format='%an%n%ae%n%cn%n%ce' "$sha" | matches && hit "autor do commit $short"
        while IFS= read -r spot; do
            hit "commit $short: $spot"
        done < <(git show --format= --unified=0 --no-color --no-ext-diff "$sha" | PATTERN="$pattern" LC_ALL=C awk '
            BEGIN { pat = tolower(ENVIRON["PATTERN"]) }
            /^\+\+\+ / { file = substr($0, 7); next }
            /^@@ / { split($3, at, ","); line = substr(at[1], 2) + 0; next }
            /^\+/ { if (tolower(substr($0, 2)) ~ pat) print file ":" line; line++; next }
        ')
    done
fi

if [ "$found" -gt 0 ]; then
    echo "check-public: $found achado(s). O texto não aparece aqui porque o log é público; abra o arquivo na linha indicada." >&2
    exit 1
fi
echo "check-public: limpo"
