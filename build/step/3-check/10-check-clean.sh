#!/usr/bin/env bash

# Detect uncommitted changes left by the build.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh
source build/lib/lib.sh

# Verify that the code generation and formatting steps have not produced
# uncommitted changes.
if git diff --exit-code --quiet; then
    exit 0
fi

# In strict mode this is an error; otherwise it is a warning.
if in_strict_mode; then
    log_error "uncommitted changes detected"
    log_notice "generated files or formatting may be out of date"
    git diff --stat
    git diff
    exit 1
else
    log_warning "uncommitted changes detected"
fi
