#!/usr/bin/env bash

# Export the BPF conformance suite's tests.

set -euo pipefail
shopt -s inherit_errexit
shopt -s nullglob

source build/lib/config.sh
source build/lib/lib.sh

exporter_source="arch/bpf/conformance/export/conformance_export.cc"
suite_lib="${BIASM_BPF_CONFORMANCE_SRC}/lib"

# Digest the export is expected to have.
#
# The export depends only on the suite's pin and the exporter.
expected_sha256="eecfc5ffcc06dc047a855872422e0a69f0327d655acc5649a7cb6e0361309db2"

# Scratch space for the exporter and its output.
mkdir -p "${BIASM_TMP_DIR}"
scratch="$("${BIASM_MKTEMP}" -d --tmpdir="${BIASM_TMP_DIR}" bpf-conformance.XXXXXX)"
trap 'rm -rf "${scratch}"' EXIT

# Compiler flags.
flags=("-std=c++20" "-O2" "-Wall" "-Wextra" "-Werror")

# Use the SDK as the sysroot on macOS.
#
# The LLVM release finds no standard library headers on macOS by itself. They
# live only in the SDK.
if on_macos; then
    sdk_path="$(xcrun --show-sdk-path)"
    flags+=("-isysroot" "${sdk_path}")
fi

# Build the exporter with the suite's parser and assembler.
#
# The compile takes two seconds. Nothing is worth keeping between runs.
exporter="${scratch}/conformance-export"
clang++ "${flags[@]}" -I "${suite_lib}/include" -o "${exporter}" \
    "${exporter_source}" \
    "${suite_lib}/src/bpf_test_parser.cc" \
    "${suite_lib}/src/bpf_assembler.cc"

# List the tests in byte order.
#
# Sorting by the locale would make the export vary between machines.
LC_COLLATE="C"
tests=("${BIASM_BPF_CONFORMANCE_SRC}/tests"/*.data)
if [[ "${#tests[@]}" -eq 0 ]]; then
    log_fatal "no conformance tests in ${BIASM_BPF_CONFORMANCE_SRC}/tests"
fi

# Export the tests.
#
# Write into scratch first. A failure then leaves no partial output.
export_path="${scratch}/conformance.jsonl"
"${exporter}" "${export_path}" "${tests[@]}"

# Check the export against its expected digest.
actual_sha256="$("${BIASM_SHA256SUM}" "${export_path}" | cut -d ' ' -f 1)"
if [[ "${actual_sha256}" != "${expected_sha256}" ]]; then
    fail_in_ci "bpf conformance export digest changed: expected ${expected_sha256}, got ${actual_sha256}"
fi

# Move the export to its final location.
mkdir -p "${BIASM_BPF_BUILD_DIR}"
mv "${export_path}" "${BIASM_BPF_CONFORMANCE_PATH}"
