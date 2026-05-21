#!/usr/bin/env bash

# Lint Markdown files.

set -euo pipefail

source build/lib/lib.sh

if in_github_actions; then
    export RUMDL_OUTPUT_FORMAT="github"
fi

rumdl check .
