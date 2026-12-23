#!/usr/bin/env bash

# Assemble and link the BPF JIT conformance harness.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh

harness_dir="jitdemo/conformance/harness"

# Scratch space for intermediate files.
mkdir -p "${VARCH_TMP_DIR}"
scratch="$("${VARCH_MKTEMP}" -d --tmpdir="${VARCH_TMP_DIR}" jitdemo-conformance-harness.XXXXXX)"
trap 'rm -rf "${scratch}"' EXIT

# Assemble and link a static AArch64 Linux executable.
llvm-mc --triple=aarch64-linux-gnu --filetype=obj -o "${scratch}/harness.o" \
    "${harness_dir}/harness.s"
ld.lld --static -o "${scratch}/harness.elf" "${scratch}/harness.o"

# Strip to a minimal executable.
#
# Required to build a deterministic executable. For example, the linker records
# its version which would change the output on every LLVM upgrade.
llvm-strip --strip-all -o "${harness_dir}/harness.elf" "${scratch}/harness.elf"
