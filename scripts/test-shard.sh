#!/usr/bin/env bash
# Runs one deterministic, module-balanced shard of repoctl's CLI integration tests.
# Usage: bash scripts/test-shard.sh <shard> <total> [--coverage]
set -euo pipefail

if [ "$#" -lt 2 ] || [ "$#" -gt 3 ]; then
  echo "usage: bash scripts/test-shard.sh <shard> <total> [--coverage]" >&2
  exit 2
fi

SHARD="$1"
TOTAL="$2"
MODE="${3:-}"

if [ "$MODE" = "--coverage" ]; then
  CMD=(cargo llvm-cov --no-report --locked -p repoctl --test cli)
elif [ -z "$MODE" ]; then
  CMD=(cargo test --locked -p repoctl --test cli)
else
  echo "unknown option: $MODE" >&2
  exit 2
fi

SCRIPT='
import sys

shard = int(sys.argv[1])
total = int(sys.argv[2])
if not (1 <= shard <= total):
    raise SystemExit(f"shard {shard} out of range 1..{total}")

mods = {}
for line in sys.stdin:
    line = line.strip()
    if line.endswith(": test"):
        name = line[:-6]
        mod = name.rsplit("::", 1)[0] if "::" in name else ""
        mods.setdefault(mod, []).append(name)

weights = {
    "languages::typescript": 3,
    "languages::library_profiles": 2,
    "languages::go": 2,
}
buckets = [[] for _ in range(total)]
loads = [0] * total
for mod in sorted(mods, key=lambda m: (-len(mods[m]) * weights.get(m, 1), m)):
    idx = min(range(total), key=lambda k: (loads[k], k))
    buckets[idx].extend(sorted(mods[mod]))
    loads[idx] += len(mods[mod]) * weights.get(mod, 1)

for name in buckets[shard - 1]:
    print(name)
'

TESTS=()
while IFS= read -r line; do
  [ -n "$line" ] && TESTS+=("$line")
done < <("${CMD[@]}" -- --list --format terse | python3 -c "$SCRIPT" "$SHARD" "$TOTAL")

if [ "${#TESTS[@]}" -eq 0 ]; then
  echo "shard $SHARD/$TOTAL selected 0 tests" >&2
  exit 1
fi

echo "Running CLI shard $SHARD/$TOTAL (${#TESTS[@]} tests)"
"${CMD[@]}" -- --exact "${TESTS[@]}"
