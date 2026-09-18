#!/usr/bin/env bash

# Generate the AArch64 ISA specification from the MRA corpus.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh

mkdir -p "${BIASM_AARCH64_SPEC_DIR}"
cargo run --quiet --bin specgen -- \
    --mra-path "${BIASM_ISA_DATA_PATH}" \
    --spec-dir "${BIASM_AARCH64_SPEC_DIR}"
