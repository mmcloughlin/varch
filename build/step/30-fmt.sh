#!/usr/bin/env bash

# Check formatting.

set -euo pipefail

build/lint/verusfmtall --check
cargo fmt --check
shfmt --indent 4 --diff .
