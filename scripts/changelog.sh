#!/usr/bin/env bash
set -euo pipefail

usage() {
	cat <<'USAGE'
usage: changelog.sh [--write]

Builds CHANGELOG.md from the pull requests merged into main (gh pr list),
one line per PR with its title and link, grouped by the day it was merged,
newest day first. Only PRs whose merge commit is in this checkout's HEAD
(git merge-base --is-ancestor) count. With no PR it is just the header.

  changelog.sh           print it
  changelog.sh --write   write CHANGELOG.md at the repo's root

gh has to be logged in. If gh fails, nothing is written and it exits 1.
USAGE
}

write=0
case "${1:-}" in
"") ;;
--write) write=1 ;;
-h | --help)
	usage
	exit 0
	;;
*)
	usage >&2
	exit 2
	;;
esac
[ $# -le 1 ] || {
	usage >&2
	exit 2
}

root=$(git rev-parse --show-toplevel)
cd "$root"

if ! prs=$(gh pr list --state merged --base main --limit 10000 \
	--json number,title,mergedAt,url,mergeCommit \
	--jq '.[] | [.mergedAt, (.number | tostring), .mergeCommit.oid, .url, .title] | @tsv'); then
	echo "changelog: gh pr list failed; CHANGELOG.md was not touched" >&2
	exit 1
fi

entries=""
while IFS=$'\t' read -r merged number oid url title; do
	[ -n "$merged" ] || continue
	git merge-base --is-ancestor "$oid" HEAD 2>/dev/null || continue
	entries+="${merged}"$'\t'"${number}"$'\t'"${url}"$'\t'"${title}"$'\n'
done <<<"$prs"

text=$(
	printf '# Changelog\n\nEscrito pelo `scripts/changelog.sh` a partir do título de cada PR que entrou no `main` por squash.\n'
	printf '%s' "$entries" | LC_ALL=C sort -t $'\t' -k1,1 | awk -F '\t' '
		{ day = substr($1, 1, 10); if (!(day in seen)) { seen[day] = 1; order[++n] = day } lines[day] = lines[day] "- **" $4 "** ([#" $2 "](" $3 "))\n" }
		END { for (i = n; i >= 1; i--) printf "\n## %s\n\n%s", order[i], lines[order[i]] }'
)

if [ "$write" -eq 1 ]; then
	printf '%s\n' "$text" >CHANGELOG.md
	echo "changelog: CHANGELOG.md written"
else
	printf '%s\n' "$text"
fi
