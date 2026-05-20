#!/usr/bin/env bash

# Report toolchain versions.

set -euo pipefail

mise --version
rustc --version
rustfmt --version
cargo --version
shellcheck --version
