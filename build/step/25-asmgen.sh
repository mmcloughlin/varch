#!/usr/bin/env bash

# Regenerate the asm crate's generated subtree from the AArch64
# spec and the committed bidsl mappings.

set -euo pipefail
shopt -s inherit_errexit
shopt -s globstar

source build/lib/config.sh

cargo run --quiet --bin asmgen -- \
    --input-spec "${BIASM_AARCH64_SPEC_PATH}" \
    --output-dir asm/src/generated \
    --clobber

# Format generated code.
verusfmt asm/src/generated/**/*.rs
cargo fmt -p asm
