#!/usr/bin/env bash
# Every commit in a PR carries who made it and for whom:
#
#   Agent: <model> on behalf of <person>
#
# as a git trailer (the last paragraph of the message, read by
# `git interpret-trailers --parse`). Only the PR's commits are checked
# (BASE..HEAD, merges included): older history doesn't have the line.
#
#   scripts/check-agent-trailer.sh BASE [HEAD]
#   scripts/check-agent-trailer.sh --person "Name" BASE [HEAD]
#
# --person (or AGENT_TRAILER_PERSON) also requires that person after
# "on behalf of"; without it, any non-empty name passes.
# Exit: 0 all good, 1 some commit failed (each one is named), 2 bad usage.
set -euo pipefail

usage() {
	echo 'usage: check-agent-trailer.sh [--person NAME] BASE [HEAD]' >&2
	exit 2
}

person="${AGENT_TRAILER_PERSON:-}"
while [ $# -gt 0 ]; do
	case "$1" in
	--person)
		[ $# -ge 2 ] || usage
		person="$2"
		shift 2
		;;
	--) shift; break ;;
	-*) usage ;;
	*) break ;;
	esac
done
[ $# -ge 1 ] && [ $# -le 2 ] || usage
base="$1"
head="${2:-HEAD}"

for rev in "$base" "$head"; do
	if ! git rev-parse --verify --quiet "$rev^{commit}" >/dev/null; then
		echo "agent-trailer: \"$rev\" is not a commit here" >&2
		exit 2
	fi
done

# One "Agent:" trailer line is good when it reads "<model> on behalf of <person>":
# the model is one word, the person isn't empty (and is $person, if given).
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
