#!/usr/bin/env bash
# Keep useful diagnostics on the GitHub checks page even without the full log.
set -uo pipefail
log=$(mktemp)
trap 'rm -f "$log"' EXIT
if ! CARGO_TERM_COLOR=never cargo "$@" 2>&1 | tee "$log"; then
    grep -A4 -E '^(error|thread .* panicked|failures:)' "$log" | head -40 | while IFS= read -r line; do
        printf '::error::%s\n' "${line//%/%25}"
    done
    exit 1
fi
