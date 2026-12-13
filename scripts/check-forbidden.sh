#!/bin/bash
set -uo pipefail
cd "$(dirname "$0")/.." || exit 2
found=0
report() {
    while IFS= read -r spot; do
        [ -n "$spot" ] || continue
        echo "  - $spot: $1"
        found=$((found + 1))
    done
}
for token in 'try!' 'as!' '@unchecked Sendable' 'nonisolated(unsafe)' '@preconcurrency' 'swift-format-ignore'; do
    report "$token" < <(grep -rnF --include='*.swift' -e "$token" Sources Tests | cut -d: -f1,2)
done
report "Any" < <(grep -rnw --include='*.swift' -e 'Any' Sources Tests | cut -d: -f1,2)
if [ "$found" -gt 0 ]; then
    echo "check-forbidden: $found uso(s) do que o AGENTS.md proíbe. JSON vira struct Decodable; estado entre threads vai num Mutex." >&2
    exit 1
fi
echo "check-forbidden: nada proibido em Sources e Tests"
