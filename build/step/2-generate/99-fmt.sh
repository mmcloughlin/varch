#!/usr/bin/env bash

# Apply code formatting in place.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh

verusfmtall
cargo fmt
shfmt --indent 4 --write .
pestfmtall
clangformatall
