#!/usr/bin/env bash

# Lint CLAUDE.md Layout sections.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/lib.sh

# Report notes outside CI only.
min_level="note"
if in_ci; then
    min_level="error"
fi

build/lint/claudemdlint --min-level "${min_level}"
