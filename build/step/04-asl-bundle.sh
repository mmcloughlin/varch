#!/usr/bin/env bash

# Bundle the MRA pseudocode into type-checkable ASL.

set -euo pipefail

source build/lib/config.sh
source build/lib/lib.sh

# The files the reference type-checks together, and a digest of each
# with its lines sorted. The bundler writes results as its workers
# finish, so the order varies between machines but the content does not.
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
    local entry name sha256 path actual

    for entry in "${bundle[@]}"; do
        read -r name sha256 <<<"${entry}"

        path="${BIASM_ASL_DIR}/${name}"
        if [[ ! -f "${path}" ]]; then
            echo "${name}"
            continue
        fi

        actual="$(canonical_sha256 "${path}")"
        if [[ "${actual}" != "${sha256}" ]]; then
            echo "${name}"
        fi
    done
}

# Nothing to do when what is on disk already matches. Bytes the
# reference has type-checked need no checking again.
if [[ -z "$(bundle_mismatches)" ]]; then
    log_info "asl bundle up to date"
    exit 0
fi

recipe="${BIASM_HERDTOOLS7_SRC}/herd/libdir/asl-pseudocode"

# The recipe hardcodes the release it bundles, and fetches that release
# itself when the data is absent. Refuse to run it against another one.
if ! grep -q "^ARCHITECTURE_RELEASE = ${BIASM_SPEC_RELEASE}\$" "${recipe}/Makefile"; then
    log_error "recipe does not bundle ${BIASM_SPEC_RELEASE}: ${recipe}/Makefile"
    exit 1
fi

# Work in a throwaway copy of the recipe, beside the rest of the build
# rather than in the system temporary directory, which may be too small
# for the 90 MB it takes.
mkdir -p "${BIASM_WORK_DIR}"
build_dir="$(mktemp -d --tmpdir="${BIASM_WORK_DIR}" aslbundle.XXXXXX)"
trap 'rm -rf "${build_dir}"' EXIT
cp -a "${recipe}/." "${build_dir}/"

# Stage the pinned inputs under the names the recipe expects. Staging
# the extracted directories but not the archives is deliberate: with an
# archive present make unpacks it over the top, because extraction
# preserves archive mtimes and the directory therefore looks older.
#
# Features.json is ours, from the open-source AARCHMRS archive rather
# than the proprietary features package the recipe would fetch. The two
# files differ but generate an identical feature enumeration.
staged=(
    "${BIASM_ISA_SPEC_NAME}"
    "${BIASM_SYSREG_SPEC_NAME}"
    "Features.json"
)
ln -sfn "${BIASM_ISA_DATA_PATH}" "${build_dir}/${BIASM_ISA_SPEC_NAME}"
ln -sfn "${BIASM_SYSREG_DATA_PATH}" "${build_dir}/${BIASM_SYSREG_SPEC_NAME}"
ln -sfn "${BIASM_AARCHMRS_DATA_PATH}/Features.json" "${build_dir}/Features.json"

# A missing staged input does not stop make, which meets it later as an
# obscure failure inside a recipe. Say so here instead.
for name in "${staged[@]}"; do
    if [[ ! -e "${build_dir}/${name}" ]]; then
        log_error "staged bundling input missing: ${name}"
        exit 1
    fi
done

# Build the bundle and type-check it with the pinned aslref. One bundler
# worker is marginally faster; LC_ALL because the rule generating
# pmu_event_types.asl ends in sort; --old-file because staged inputs are
# never to be remade.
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
        actual="$(canonical_sha256 "${BIASM_ASL_DIR}/${name}")"
        echo "    \"${name} ${actual}\"" >&2
    done <<<"${mismatched}"

    if in_ci; then
        exit 1
    fi
fi
