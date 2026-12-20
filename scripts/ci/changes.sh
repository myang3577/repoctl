#!/usr/bin/env bash
# Print `docs-only` when every changed file in a pull request matches the skip list;
# otherwise print `full`. Any non-PR event, empty diff, or diff error prints `full`.
#
# Usage: bash scripts/ci/changes.sh <event-name> [base-sha] [head-sha]
set -euo pipefail

event="${1:-}"
base_sha="${2:-}"
head_sha="${3:-}"

if [ "$event" != "pull_request" ]; then
  echo "full"
  exit 0
fi

case "$base_sha" in
  "" | -*)
    echo "full"
    exit 0
    ;;
esac

case "$head_sha" in
  "" | -*)
    echo "full"
    exit 0
    ;;
esac

# None of the repository's tests or embedded configs depend on Markdown files,
# so `*.md` anywhere is safe to skip.
is_docs_only() {
  case "$1" in
    *.md | docs/* | .agents/*)
      return 0
      ;;
    LICENSE*)
      case "$1" in
        */*) return 1 ;;
        *) return 0 ;;
      esac
      ;;
    *)
      return 1
      ;;
  esac
}

tmp=""
cleanup() {
  if [ -n "$tmp" ]; then
    rm -f "$tmp"
  fi
}
trap cleanup EXIT

if ! tmp="$(mktemp 2>/dev/null)"; then
  echo "full"
  exit 0
fi

if ! git diff --name-only --no-renames -z "${base_sha}...${head_sha}" -- > "$tmp" 2>/dev/null; then
  echo "full"
  exit 0
fi

count=0
while IFS= read -r -d '' path; do
  count=$((count + 1))
  if ! is_docs_only "$path"; then
    echo "full"
    exit 0
  fi
done < "$tmp"

if [ "$count" -eq 0 ]; then
  echo "full"
  exit 0
fi

echo "docs-only"
