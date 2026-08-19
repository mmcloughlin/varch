#!/usr/bin/env bash

# Regenerate bidsl example outputs from their .bi sources.

set -euo pipefail
shopt -s inherit_errexit
shopt -s nullglob

for source in bidsl/example/*.bi; do
    base="${source%.bi}"
    for ext in json uni rs; do
        cargo run --quiet --bin bidsl -- \
            --input "${source}" \
            --output "${base}.${ext}"
    done
    verusfmt "${base}.rs"
done
