#!/usr/bin/env bash

# Export the typed ASL tree from the pseudocode bundle.

set -euo pipefail
shopt -s inherit_errexit
shopt -s nullglob

source build/lib/config.sh
source build/lib/lib.sh

exporter_dir="asl/aslexport"

# Declarations the export is expected to hold.
#
# A count, not a digest: the bundler orders its output
# non-deterministically and the export inherits that.
expected_decls=27920

# Scratch space for the exporter's build tree and its output.
mkdir -p "${BIASM_TMP_DIR}"
scratch="$("${BIASM_MKTEMP}" -d --tmpdir="${BIASM_TMP_DIR}" aslexport.XXXXXX)"
trap 'rm -rf "${scratch}"' EXIT

# Build the exporter against the installed reference library.
#
# The build tree goes to scratch: a cold compile is under a second, so
# nothing is worth keeping between runs.
opam install "${exporter_dir}/aslexport.opam" \
    --switch "${BIASM_OCAML_VERSION}" --deps-only --yes
OCAMLPATH="${BIASM_HERDTOOLS7_PREFIX}/lib" \
    opam exec --switch "${BIASM_OCAML_VERSION}" -- \
    dune build --root "${exporter_dir}" --build-dir "${scratch}/build" \
    ./aslexport.exe
exporter="${scratch}/build/default/aslexport.exe"

bundle=("${BIASM_ASL_DIR}"/*.asl)
if [[ "${#bundle[@]}" -eq 0 ]]; then
    log_error "no ASL bundle in ${BIASM_ASL_DIR}"
    exit 1
fi

# Stamp file recording what produced the export.
#
# The binary's digest stands for everything compiled into it, sources and
# libraries alike. ocamlopt's output is reproducible, so dune decides what to
# rebuild and this identifies the result. The bundle is digested as well,
# since the generator producing part of it can move while every pin stays put.
stamp="${BIASM_ASL_DIR}/.exported"
exporter_sha256="$("${BIASM_SHA256SUM}" "${exporter}" | cut -d ' ' -f 1)"
profile_sha256="$(canonical_sha256 \
    "${BIASM_ASL_PROFILE_PROCESSOR_PATH}" \
    "${BIASM_ASL_PROFILE_IMPLEMENTATION_PATH}" \
    "${BIASM_ASL_PROFILE_STATE_PATH}")"
bundle_sha256="$(canonical_sha256 "${bundle[@]}")"
stamp_content="release=${BIASM_SPEC_RELEASE} aslexport=${exporter_sha256} profile=${profile_sha256} bundle=${bundle_sha256}"

# Skip if the export came from the current pins and bundle.
if [[ -s "${BIASM_ASL_EXPORT_PATH}" && -f "${stamp}" ]] &&
    [[ "$(cat "${stamp}")" == "${stamp_content}" ]]; then
    log_info "asl export up to date"
    exit 0
fi

# Generate the ASL export.
#
# Write into the scratch space first, to avoid leaving partial output on
# failure.  OCaml garbage collector settings are tuned to mitigate the large
# memory usage of the exporter.
#
# The profile's state and implementation-defined behavior join the bundle as
# sources, and its processor comes last: a patch replaces declarations in the
# tree built from the files named before it, where an `implementation` function
# stands beside the `impdef` it overrides and so has to be a source.
export_path="${scratch}/export.jsonl"
OCAMLRUNPARAM="o=20,s=8M" "${exporter}" --output "${export_path}" \
    "${bundle[@]}" \
    "${BIASM_ASL_PROFILE_STATE_PATH}" \
    "${BIASM_ASL_PROFILE_IMPLEMENTATION_PATH}" \
    --patch "${BIASM_ASL_PROFILE_PROCESSOR_PATH}"

# Check the number of declarations exported.
#
# The export includes a header line, so subtract one to get the actual
# declaration count. Raise an error under CI, but allow drift during local
# development.
lines="$(wc -l <"${export_path}")"
decls=$((lines - 1))
log_info "exported ${decls} declarations"

if [[ "${decls}" -ne "${expected_decls}" ]]; then
    message="asl export declarations changed: expected ${expected_decls}, got ${decls}"
    if in_ci; then
        log_error "${message}"
        exit 1
    fi

    log_warning "${message}"
fi

# Move the export to its final location and record the stamp.
mv "${export_path}" "${BIASM_ASL_EXPORT_PATH}"
echo "${stamp_content}" >"${stamp}"
