#!/usr/bin/env bash

# Regenerate the sem crate's specifications.

set -euo pipefail
shopt -s inherit_errexit
shopt -s globstar

source build/lib/config.sh

cargo run --quiet --bin semc -- emit \
    --output-dir arch/aarch64/sem/src/generated \
    --clobber

# Format generated code.
verusfmt arch/aarch64/sem/src/generated/**/*.rs
cargo fmt -p aarch64-sem
