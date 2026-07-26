#!/usr/bin/env bash

# Bundle the MRA pseudocode into type-checkable ASL.

set -euo pipefail

source build/lib/config.sh
source build/lib/lib.sh

# Expected ASL files and their digests.
#
# Note the digests are of the files with their lines sorted. Unfortunately, the
# herdtools bundler writes some files in non-deterministic order, so the digests
# help ensure correctness despite this variability.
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

# Stamp file recording what input versions produced the bundle.
stamp="${BIASM_ASL_DIR}/.generated"
stamp_content="herdtools7=${BIASM_HERDTOOLS7_SHA} release=${BIASM_SPEC_RELEASE}"

# Skip if the bundle came from the current pins and matches its digests.
if [[ -f "${stamp}" && "$(cat "${stamp}")" == "${stamp_content}" ]] &&
    [[ -z "$(bundle_mismatches)" ]]; then
    log_info "asl bundle up to date"
    exit 0
fi

pseudocode_dir="${BIASM_HERDTOOLS7_SRC}/herd/libdir/asl-pseudocode"

# Refuse to bundle a release other than the one we pin.
#
# The bundler hardcodes its release, and downloads that release itself when the
# data is absent.
if ! grep -Fxq "ARCHITECTURE_RELEASE = ${BIASM_SPEC_RELEASE}" "${pseudocode_dir}/Makefile"; then
    log_error "bundler does not target ${BIASM_SPEC_RELEASE}: ${pseudocode_dir}/Makefile"
    exit 1
fi

# Temporary build directory.
mkdir -p "${BIASM_TMP_DIR}"
build_dir="$(mktemp -d --tmpdir="${BIASM_TMP_DIR}" aslbundle.XXXXXX)"
trap 'rm -rf "${build_dir}"' EXIT
cp -a "${pseudocode_dir}/." "${build_dir}/"

# Stage the pinned data under the names the bundler expects.
#
# This both ensures we use the same version of the MRA, and prevents duplicate
# data downloads. Stage only the extracted directories, never the archives:
# with an archive present make unpacks it over the staged directory, because
# extraction preserves archive mtimes and so the directory looks older.
staged=(
    "${BIASM_ISA_SPEC_NAME}"
    "${BIASM_SYSREG_SPEC_NAME}"
    "Features.json"
)
ln -sfn "${BIASM_ISA_DATA_PATH}" "${build_dir}/${BIASM_ISA_SPEC_NAME}"
ln -sfn "${BIASM_SYSREG_DATA_PATH}" "${build_dir}/${BIASM_SYSREG_SPEC_NAME}"
ln -sfn "${BIASM_AARCHMRS_DATA_PATH}/Features.json" "${build_dir}/Features.json"

# Verify that all staged inputs are present.
for name in "${staged[@]}"; do
    if [[ ! -e "${build_dir}/${name}" ]]; then
        log_error "staged bundling input missing: ${name}"
        exit 1
    fi
done

# Build the bundle and type-check it with aslref.
#
# One bundler worker is marginally faster; LC_ALL because the rule generating
# pmu_event_types.asl ends in sort; --old-file because staged inputs are never
# to be remade.
old_files=()
for name in "${staged[@]}"; do
    old_files+=("--old-file=${name}")
done

LC_ALL=C make -C "${build_dir}" type-check \
    ASLREF="${BIASM_ASLREF_PATH}" \
    BUNDLER_JOBS="--jobs 1" \
    "${old_files[@]}"

# Copy out exactly the files aslref type-checks together.
rm -rf "${BIASM_ASL_DIR}"
mkdir -p "${BIASM_ASL_DIR}"
for entry in "${bundle[@]}"; do
    read -r name _ <<<"${entry}"
    cp "${build_dir}/${name}" "${BIASM_ASL_DIR}/"
done

# Check what we produced against the expected digests.
#
# An error under continuous integration and a warning locally, so that a
# deliberate bump of the data or herdtools7 pin does not block the local loop.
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

# Record what produced the bundle, now that it is built and checked.
echo "${stamp_content}" >"${stamp}"
