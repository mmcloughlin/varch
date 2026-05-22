#!/usr/bin/env bash

# Report toolchain versions.

set -euo pipefail

rustc --version
rustfmt --version
cargo --version
verus --version
shellcheck --version
shfmt --version
rumdl --version
actionlint --version
