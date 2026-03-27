#!/usr/bin/env bash

set -euo pipefail

# Setup.
script_directory=$(cd $(dirname ${BASH_SOURCE[0]}) && pwd)
source "${script_directory}/../lib/lib.sh"

# Verify that code generation steps have not produced uncommitted changes.
if ! git diff --exit-code --quiet; then
    log_error "uncommitted changes detected"
    log_notice "generated files may be out of date"
    git diff --stat
    exit 1
fi
