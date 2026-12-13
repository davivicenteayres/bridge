#!/usr/bin/env bash
set -euo pipefail

usage() {
	cat <<'USAGE'
usage: check-agent-trailer.sh [--person NAME] BASE [HEAD]

Checks that every commit in BASE..HEAD (HEAD defaults to HEAD, merges
included) ends with the trailer

  Agent: <model> on behalf of <person>

in the last paragraph of its message, as read by
`git interpret-trailers --parse`. The model is one word and the person
isn't empty. --person NAME (or AGENT_TRAILER_PERSON) also requires that
person. Each commit without it is named.

Exit: 0 all good, 1 some commit failed, 2 bad usage.
USAGE
}

die_usage() {
	usage >&2
	exit 2
}

person="${AGENT_TRAILER_PERSON:-}"
while [ $# -gt 0 ]; do
	case "$1" in
	-h | --help)
		usage
		exit 0
		;;
	--person)
		[ $# -ge 2 ] || die_usage
		person="$2"
		shift 2
		;;
	--) shift; break ;;
	-*) die_usage ;;
	*) break ;;
	esac
done
[ $# -ge 1 ] && [ $# -le 2 ] || die_usage
base="$1"
head="${2:-HEAD}"

for rev in "$base" "$head"; do
	if ! git rev-parse --verify --quiet "$rev^{commit}" >/dev/null; then
		echo "agent-trailer: \"$rev\" is not a commit here" >&2
		exit 2
	fi
done

good_line() {
	local value="${1#Agent: }" model who
	case "$value" in
	*" on behalf of "*) ;;
	*) return 1 ;;
	esac
	model="${value%% on behalf of *}"
	who="${value#* on behalf of }"
	who="${who%"${who##*[![:space:]]}"}"
	[ -n "$model" ] && [[ "$model" != *[[:space:]]* ]] || return 1
	[ -n "$who" ] || return 1
	[ -z "$person" ] || [ "$who" = "$person" ]
}

count=0
failed=0
while IFS= read -r sha; do
	[ -n "$sha" ] || continue
	count=$((count + 1))
	ok=0
	while IFS= read -r line; do
		case "$line" in
		"Agent: "*) if good_line "$line"; then ok=1; fi ;;
		esac
	done < <(git log -1 --format=%B "$sha" | git interpret-trailers --parse)
	if [ "$ok" -eq 0 ]; then
		failed=$((failed + 1))
		echo "agent-trailer: commit $(git log -1 --format='%h %s' "$sha")" >&2
	fi
done < <(git rev-list "$base..$head")

if [ "$failed" -gt 0 ]; then
	want="<person>"
	[ -z "$person" ] || want="$person"
	echo "agent-trailer: $failed of $count commit(s) lack the last-paragraph line \"Agent: <model> on behalf of $want\"" >&2
	exit 1
fi
echo "agent-trailer: $count commit(s) ok"
