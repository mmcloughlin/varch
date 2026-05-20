#!/usr/bin/env bash

# Report toolchain versions.

set -euo pipefail

rustc --version
rustfmt --version
cargo --version
shellcheck --version
rumdl --version
