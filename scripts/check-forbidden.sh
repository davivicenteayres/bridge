#!/bin/bash
set -uo pipefail
cd "$(dirname "$0")/.." || exit 2
for folder in Sources Tests; do
    [ -d "$folder" ] || { echo "check-forbidden: a pasta $folder não existe; nada foi conferido." >&2; exit 2; }
done
found=0
report() {
    while IFS= read -r spot; do
        [ -n "$spot" ] || continue
        echo "  - $spot: $1"
        found=$((found + 1))
    done
}
for token in '@unchecked Sendable' 'nonisolated(unsafe)' '@preconcurrency' 'swift-format-ignore'; do
    report "$token" < <(grep -rnF --include='*.swift' -e "$token" Sources Tests | cut -d: -f1,2)
done
report "try!" < <(grep -rnE --include='*.swift' -e '(^|[^A-Za-z0-9_])try!' Sources Tests | cut -d: -f1,2)
report "as!" < <(grep -rnE --include='*.swift' -e '(^|[^A-Za-z0-9_])as!' Sources Tests | cut -d: -f1,2)
report "Any" < <(grep -rnw --include='*.swift' -e 'Any' Sources Tests | cut -d: -f1,2)
report "waitUntilExit no teste (use TestProcess.run)" < <(grep -rnF --include='*.swift' -e 'waitUntilExit' Tests | grep -v '/TestProcess\.swift:' | cut -d: -f1,2)
if [ "$found" -gt 0 ]; then
    echo "check-forbidden: $found uso(s) do que o AGENTS.md proíbe. JSON vira struct Decodable; estado entre threads vai num Mutex." >&2
    exit 1
fi
echo "check-forbidden: nada proibido em Sources e Tests"
