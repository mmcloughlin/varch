#!/usr/bin/env bash

# Lint shell scripts with shellcheck.

set -euo pipefail

find build -type f -name '*.sh' -not -path 'build/lib/*' -print0 |
    xargs -0 shellcheck
