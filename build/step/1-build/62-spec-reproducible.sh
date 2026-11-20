#!/usr/bin/env bash

# Check that the specification derivation is reproducible.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh
source build/lib/lib.sh

# Scratch space for one specification per derivation.
mkdir -p "${BIASM_TMP_DIR}"
scratch="$("${BIASM_MKTEMP}" -d --tmpdir="${BIASM_TMP_DIR}" specrepro.XXXXXX)"
trap 'rm -rf "${scratch}"' EXIT

# Derive the specification twice.
for run in first second; do
    cargo run --quiet --bin aarch64-specgen -- generate \
        --spec-dir "${scratch}/${run}/aarch64"
    cargo run --quiet --bin bpf-specgen -- --spec-dir "${scratch}/${run}/bpf"
done

# Report where the two derivations differ.
if ! diff -r "${scratch}/first" "${scratch}/second"; then
    fail_if_strict "the specification differs between two derivations"
fi
