#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
swift package dump-package | python3 -c '
import json, sys
targets = {t["name"]: t for t in json.load(sys.stdin)["targets"]}
def deps(name):
    out = []
    for d in targets[name]["dependencies"]:
        kind, value = next(iter(d.items()))
        out.append(value[0] if kind in ("byName", "target") else "product:" + value[0])
    return sorted(out)
problems = []
if deps("kb-run-build") != ["BuildGateCore"]:
    problems.append("kb-run-build depende de %s; só pode depender do BuildGateCore" % deps("kb-run-build"))
if deps("BuildGateCore"):
    problems.append("BuildGateCore depende de %s; precisa ficar sem dependência" % deps("BuildGateCore"))
for p in problems:
    print("privileged-deps: " + p, file=sys.stderr)
if problems:
    sys.exit(1)
print("privileged-deps: kb-run-build só com o BuildGateCore")
'
