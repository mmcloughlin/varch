#!/usr/bin/env bash

# Detect drift in generated files.

set -euo pipefail

source build/lib/lib.sh

# Verify that code generation steps have not produced uncommitted changes.
if git diff --exit-code --quiet; then
    exit 0
fi

# In CI this is an error; locally it is a warning.
if in_ci; then
    log_error "uncommitted changes detected"
    log_notice "generated files may be out of date"
    git diff --stat
    git diff
    exit 1
else
    log_warning "uncommitted changes detected"
fi
