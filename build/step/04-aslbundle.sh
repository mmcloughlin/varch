#!/usr/bin/env bash

# Bundle the MRA pseudocode into type-checkable ASL.

set -euo pipefail

source build/lib/config.sh
source build/lib/lib.sh

# The files the reference type-checks together, with digests of their
# sorted lines rather than of their bytes. The bundler hands its work to
# a thread pool and writes results as they finish, so the order of the
# generated functions is stable on one machine but not across machines.
# Sorting compares what was generated without its order. A mismatch means
# the recipe's rules or the architecture data moved; the step prints the
# new entries to paste over these.
bundle=(
    "features.asl a2e00863f4467e5a32cf3c8c17d313859b609f879bfdcdcb8c83964111d53b20"
    "all_system_registers.asl e35687d55d8a770ab38fe36e59974c3dd6071b30d9c54753d52ebba9577cc4d9"
    "all_instructions.asl c9779ee7cbefd70e325e2fc4b2824a260eb971919bd1bbb3cf05b62ec34f2b02"
    "shared_pseudocode.asl 6b77aa6ff5e22b1f667d76573402db44158b4888c7d7b81991f37741d1c4642c"
    "type-checking-implementations.asl 1eaf75140130bfb623cb1a5c6f33532c11d356b1463297b40630109b08c516ad"
    "pmu_event_types.asl 584e507c5ed323663f87c39508383440c57851d57443788a6a3351fa1ac36625"
    "trbmpam_el1.asl 0d41445bd7e9e47593bf9807fd727e4aa8bb3dc1b5306bcd4220ff2f05991533"
)

# Digest of a bundle file with its lines in sorted order.
function canonical_sha256() {
    LC_ALL=C sort "${1}" | sha256sum | cut -d ' ' -f 1
}

# Names of bundle files that are missing or do not match their digest.
function bundle_mismatches() {
    local entry name sha256 path

    for entry in "${bundle[@]}"; do
        read -r name sha256 <<<"${entry}"
        path="${BIASM_ASL_DIR}/${name}"
        if [[ ! -f "${path}" || "$(canonical_sha256 "${path}")" != "${sha256}" ]]; then
            echo "${name}"
        fi
    done
}

# Nothing to do when what is on disk already matches. Bytes identical to
# a bundle the reference has type-checked do not need checking again.
if [[ -z "$(bundle_mismatches)" ]]; then
    log_info "asl bundle up to date"
    exit 0
fi

recipe="${BIASM_HERDTOOLS7_SRC}/herd/libdir/asl-pseudocode"
build_dir="${BIASM_SCRATCH_DIR}/aslbundle"

# The recipe hardcodes the release it bundles. Fail loudly if that and
# our data pin diverge, rather than let it fetch something unpinned.
grep -q "^ARCHITECTURE_RELEASE = ${BIASM_SPEC_RELEASE}\$" "${recipe}/Makefile"

# Work in a throwaway copy. It has to be fresh every time: --old-file
# below also suppresses rebuilding on account of a changed input, so a
# kept tree could go on serving output from an older data pin.
rm -rf "${build_dir}"
mkdir -p "${build_dir}"
cp -a "${recipe}/." "${build_dir}/"

# Stage the pinned inputs under the names the recipe expects. Only the
# extracted directories are staged. Leaving the archives absent is what
# keeps make from unpacking them over the top, since it will not build
# an absent intermediate whose target is already there.
#
# Features.json is ours, from the open-source AARCHMRS archive, rather
# than from the proprietary features package the recipe would fetch. The
# two files differ, but the feature enumeration generated from either is
# byte-identical.
staged=(
    "${BIASM_ISA_SPEC_NAME}"
    "${BIASM_SYSREG_SPEC_NAME}"
    "Features.json"
)
ln -sfn "${BIASM_ISA_DATA_PATH}" "${build_dir}/${BIASM_ISA_SPEC_NAME}"
ln -sfn "${BIASM_SYSREG_DATA_PATH}" "${build_dir}/${BIASM_SYSREG_SPEC_NAME}"
ln -sfn "${BIASM_AARCHMRS_DATA_PATH}/Features.json" "${build_dir}/Features.json"

# A staged input that is missing does not stop make, which discovers it
# later as an obscure failure inside a recipe. Say so here instead.
for name in "${staged[@]}"; do
    if [[ ! -e "${build_dir}/${name}" ]]; then
        log_error "staged bundling input missing: ${name}"
        exit 1
    fi
done

# Build the bundle and type-check it with the pinned aslref. One bundler
# worker, which is marginally faster and keeps successive runs here from
# churning the output order; LC_ALL, because the rule generating
# pmu_event_types.asl ends in sort; and --old-file to say that staged
# inputs are never to be remade.
old_files=()
for name in "${staged[@]}"; do
    old_files+=("--old-file=${name}")
done

LC_ALL=C make -C "${build_dir}" type-check \
    ASLREF="${BIASM_ASLREF_PATH}" \
    BUNDLER_JOBS="--jobs 1" \
    "${old_files[@]}"

# Copy out exactly the files the recipe type-checks together.
rm -rf "${BIASM_ASL_DIR}"
mkdir -p "${BIASM_ASL_DIR}"
for entry in "${bundle[@]}"; do
    read -r name _ <<<"${entry}"
    cp "${build_dir}/${name}" "${BIASM_ASL_DIR}/"
done

# Check what we produced against the pins. An error under continuous
# integration and a warning locally, so that a deliberate bump of the
# data or herdtools7 pin does not block the local loop.
mismatched="$(bundle_mismatches)"
if [[ -n "${mismatched}" ]]; then
    if in_ci; then
        log_error "asl bundle digests changed"
    else
        log_warning "asl bundle digests changed"
    fi

    while read -r name; do
        echo "    \"${name} $(canonical_sha256 "${BIASM_ASL_DIR}/${name}")\"" >&2
    done <<<"${mismatched}"

    if in_ci; then
        exit 1
    fi
fi
