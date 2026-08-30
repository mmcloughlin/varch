#!/usr/bin/env bash

# Lint Markdown files.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/lib.sh

if in_github_actions; then
    export RUMDL_OUTPUT_FORMAT="github"
fi

rumdl check .
