#!/usr/bin/env bash

# Generate the AArch64 ISA specification from the MRA corpus.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh

cargo run --quiet --bin specgen -- \
    --mra-path "${BIASM_ISA_DATA_PATH}" \
    >"${BIASM_AARCH64_SPEC_PATH}"
