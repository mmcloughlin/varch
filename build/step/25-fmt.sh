#!/usr/bin/env bash

# Apply code formatting in place.

set -euo pipefail

build/lint/verusfmtall
cargo fmt
shfmt --indent 4 --write .
build/lint/pestfmtall
