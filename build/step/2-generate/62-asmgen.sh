#!/usr/bin/env bash

# Regenerate each target's assembler crate from its specification.

set -euo pipefail
shopt -s inherit_errexit
shopt -s globstar

source build/lib/config.sh

# Generate an assembler's source tree.
function generate_assembler() {
    local spec_dir="${1}"
    local crate_dir="${2}"
    local package="${3}"

    cargo run --quiet --bin asmgen -- \
        --spec-dir "${spec_dir}" \
        --output-dir "${crate_dir}/src/generated" \
        --clobber

    verusfmt "${crate_dir}"/src/generated/**/*.rs
    cargo fmt -p "${package}"
}

# AArch64 assembler.
generate_assembler "${BIASM_AARCH64_SPEC_DIR}" arch/aarch64/asm aarch64-asm

# BPF assembler.
generate_assembler "${BIASM_BPF_SPEC_DIR}" arch/bpf/asm bpf-asm
