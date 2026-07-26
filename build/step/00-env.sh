#!/usr/bin/env bash

# Report toolchain versions.

set -euo pipefail

rustc --version
rustfmt --version
cargo --version
verus --version
z3 --version
verusfmt --version
cargo deny --version
llvm-mc --version
shellcheck --version
shfmt --version
pestfmt --version
rumdl --version
rulesync --version
actionlint --version
python3 --version
opam --version
