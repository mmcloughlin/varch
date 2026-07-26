#!/usr/bin/env bash

# Bundle the MRA pseudocode into type-checkable ASL.

set -euo pipefail

source build/lib/config.sh
source build/lib/lib.sh

# The files the reference type-checks together, with the digests its
# pinned recipe produces from our pinned data. A mismatch means one of
# those moved; the step prints the new entries to paste over these.
bundle=(
    "features.asl 2064f7139c7f3892880d833bda25a81d3378bf9d116d3fe9128c33fc4812c343"
    "all_system_registers.asl 52f1fa96c399bd47f99af8b86e2bf907ca70db94839a2ea3b186cec55188a169"
    "all_instructions.asl a2926a511c9cecbdba8a1ff0acc5004fc08d4328b5e125c2d78dbf9aa35b6cf9"
    "shared_pseudocode.asl 92510e4f1c42987bcea8768b10fd6497e500b1d61da90a18c0444f81a23999bc"
    "type-checking-implementations.asl afc236eba5268173cdca8a503d205c2069da839b78b124dca737bcd91605ca0d"
    "pmu_event_types.asl 584e507c5ed323663f87c39508383440c57851d57443788a6a3351fa1ac36625"
    "trbmpam_el1.asl 10ccad1e67974181806bc2cb776bd851a1eee316420616a1f04d2dbf498ab9bd"
)

# Names of bundle files that are missing or do not match their digest.
function bundle_mismatches() {
    local entry name sha256

    for entry in "${bundle[@]}"; do
        read -r name sha256 <<<"${entry}"
        if ! check_sha256 "${BIASM_ASL_DIR}/${name}" "${sha256}" >/dev/null 2>&1; then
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
# worker, because with more it writes declarations in completion order;
# LC_ALL, because the rule generating pmu_event_types.asl ends in sort;
# and --old-file to say that staged inputs are never to be remade.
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
        echo "    \"${name} $(sha256sum <"${BIASM_ASL_DIR}/${name}" | cut -d ' ' -f 1)\"" >&2
    done <<<"${mismatched}"

    if in_ci; then
        exit 1
    fi
fi
