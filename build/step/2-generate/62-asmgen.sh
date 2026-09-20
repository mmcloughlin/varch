#!/usr/bin/env bash

# Regenerate the AArch64 assembler crate from its specification.

set -euo pipefail
shopt -s inherit_errexit
shopt -s globstar

source build/lib/config.sh

cargo run --quiet --bin asmgen -- \
    --spec-dir "${BIASM_AARCH64_SPEC_DIR}" \
    --output-dir arch/aarch64/asm/src/generated \
    --clobber

# Format generated code.
verusfmt arch/aarch64/asm/src/generated/**/*.rs
cargo fmt -p aarch64-asm
