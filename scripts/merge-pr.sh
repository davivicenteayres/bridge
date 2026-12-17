#!/usr/bin/env bash
set -euo pipefail

usage() {
	cat <<'USAGE'
usage: merge-pr.sh [--dry-run] PR SHA

Squash-merges pull request PR once ci-ok is green, only at the reviewed
head SHA (40 hex), with a message git reads the trailers from:

  <PR title> (#PR)

  - <subject of each commit in the PR, merges of main left out>

  Co-Authored-By: <from the head commit>
  Agent: <model> on behalf of <person, from the head commit>

Runs gh pr merge PR --squash --auto --match-head-commit SHA --subject …
--body …. --dry-run prints the subject and the body and merges nothing.

While GitHub has not worked out whether the PR can merge
(mergeStateStatus UNKNOWN, right after main moves), it waits
(MERGE_PR_POLL seconds, MERGE_PR_TRIES times). After gh, it reads the PR
again: merged at SHA or auto-merge armed is a success, whatever gh said.
If neither, it tries gh once more.

Exit: 0 merged, armed or printed; 1 refused (head moved, no Agent
trailer, gh failed twice, merged at another head); 2 bad usage.
USAGE
}

die_usage() {
	usage >&2
	exit 2
}

refuse() {
	echo "merge-pr: $*" >&2
	exit 1
}

dry=0
while [ $# -gt 0 ]; do
	case "$1" in
	-h | --help)
		usage
		exit 0
		;;
	--dry-run)
		dry=1
		shift
		;;
	--) shift; break ;;
	-*) die_usage ;;
	*) break ;;
	esac
done
[ $# -eq 2 ] || die_usage
pr="$1"
sha="$2"
[[ "$pr" =~ ^[1-9][0-9]{0,6}$ ]] || die_usage
[[ "$sha" =~ ^[0-9a-f]{40}$ ]] || die_usage

head=$(gh pr view "$pr" --json headRefOid --jq .headRefOid) || refuse "não consegui ler o PR #$pr"
[ "$head" = "$sha" ] || refuse "o head do PR #$pr é $head, não $sha: o que foi revisado não é o que entraria"

title=$(gh pr view "$pr" --json title --jq .title) || refuse "não consegui ler o título do PR #$pr"
[ -n "$title" ] || refuse "o PR #$pr está sem título"

subjects=$(gh pr view "$pr" --json commits --jq '.commits[].messageHeadline') || refuse "não consegui ler os commits do PR #$pr"
last=$(gh pr view "$pr" --json commits --jq '.commits[-1].messageHeadline + "\n\n" + .commits[-1].messageBody') ||
	refuse "não consegui ler o commit do head do PR #$pr"

agent=""
coauthors=()
while IFS= read -r line; do
	case "$line" in
	"Agent: "*" on behalf of "?*) [ -n "$agent" ] || agent="$line" ;;
	[Cc]o-[Aa]uthored-[Bb]y:\ ?*) coauthors+=("Co-Authored-By: ${line#*: }") ;;
	esac
done < <(printf '%s\n' "$last" | git interpret-trailers --parse)
model="${agent#Agent: }"
model="${model%% on behalf of *}"
[ -n "$agent" ] && [ -n "$model" ] && [[ "$model" != *[[:space:]]* ]] ||
	refuse "o commit do head ($sha) não tem a linha \"Agent: <modelo> on behalf of <pessoa>\" no último parágrafo"

summary=""
while IFS= read -r subject; do
	[ -n "$subject" ] || continue
	case "$subject" in
	"Merge "*) continue ;;
	esac
	summary+="- $subject"$'\n'
done <<<"$subjects"

body=""
[ -z "$summary" ] || body+="$summary"$'\n'
for line in ${coauthors[@]+"${coauthors[@]}"}; do
	body+="$line"$'\n'
done
body+="$agent"

subject="$title (#$pr)"
printf '%s\n\n%s\n' "$subject" "$body" | git interpret-trailers --parse | grep -qxF "$agent" ||
	refuse "a mensagem montada não deixou o Agent como trailer (bug do script)"

if [ "$dry" -eq 1 ]; then
	printf '%s\n\n%s\n' "$subject" "$body"
	exit 0
fi
poll=${MERGE_PR_POLL:-3}
tries=${MERGE_PR_TRIES:-10}
[[ "$poll" =~ ^[0-9]+$ ]] && [[ "$tries" =~ ^[1-9][0-9]*$ ]] || die_usage

read_state() {
	gh pr view "$pr" --json state,mergeStateStatus,headRefOid,autoMergeRequest \
		--jq '[.state, .mergeStateStatus, .headRefOid, (.autoMergeRequest != null)] | @tsv'
}

state=""
settled() {
	local i
	for ((i = 1; i <= tries; i++)); do
		state=$(read_state) || refuse "não consegui ler o estado do PR #$pr"
		[ "$(cut -f1 <<<"$state")" = "OPEN" ] && [ "$(cut -f4 <<<"$state")" = "false" ] &&
			[ "$(cut -f2 <<<"$state")" = "UNKNOWN" ] || return 0
		[ "$i" -eq "$tries" ] || sleep "$poll"
	done
	refuse "o GitHub não disse se o PR #$pr pode entrar (mergeStateStatus UNKNOWN); tente de novo daqui a pouco"
}

done_already() {
	local status merged_head armed
	status=$(cut -f1 <<<"$state")
	merged_head=$(cut -f3 <<<"$state")
	armed=$(cut -f4 <<<"$state")
	if [ "$status" = "MERGED" ]; then
		[ "$merged_head" = "$sha" ] || refuse "o PR #$pr entrou, mas com o head $merged_head, não $sha"
		echo "merge-pr: #$pr entrou em $sha"
		exit 0
	fi
	if [ "$status" = "OPEN" ] && [ "$armed" = "true" ]; then
		if [ "$merged_head" != "$sha" ]; then
			gh pr merge "$pr" --disable-auto ||
				refuse "o PR #$pr está armado com o head $merged_head, não $sha, e não consegui desarmar: desarme à mão (gh pr merge $pr --disable-auto), senão entra o que ninguém revisou"
			refuse "o PR #$pr estava armado com o head $merged_head, não $sha: desarmei, porque o que foi revisado não é o que entraria"
		fi
		echo "merge-pr: #$pr entra em $sha quando o ci-ok ficar verde"
		exit 0
	fi
}

for attempt in 1 2; do
	settled
	if gh pr merge "$pr" --squash --auto --match-head-commit "$sha" --subject "$subject" --body "$body"; then
		settled
		done_already
		refuse "o gh pr merge respondeu ok, mas o PR #$pr não entrou nem ficou armado ($(cut -f1,2 <<<"$state"))"
	fi
	settled
	done_already
	[ "$attempt" -eq 2 ] || echo "merge-pr: o gh pr merge falhou com o PR em $(cut -f1,2 <<<"$state" | tr '\t' ' '); tento de novo" >&2
done
refuse "o gh pr merge falhou duas vezes, e o PR #$pr não entrou nem ficou armado ($(cut -f1,2 <<<"$state" | tr '\t' ' '))"
