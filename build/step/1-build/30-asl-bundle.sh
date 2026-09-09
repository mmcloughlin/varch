#!/usr/bin/env bash

# Bundle the MRA pseudocode into type-checkable ASL.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh
source build/lib/lib.sh

# The per-instruction file, which we generate rather than take from the bundler.
instructions="all_instructions.asl"

# System registers the bundler is told to skip.
#
# The first three come from the herdtools bundler's own list.  The rest are the
# external RAS error records which expand to a huge amount of ASL code.  No
# other bundled code references the error records, so we ignore them to avoid
# the cost of processing them.
ignored_regs=(
    "ERRGSR<m>"
    "CNTVOFF<n>"
    "TRBMPAM_EL1"
    "ERR<n>ADDR"
    "ERR<n>CTLR"
    "ERR<n>FR"
    "ERR<n>MISC0"
    "ERR<n>MISC1"
    "ERR<n>MISC2"
    "ERR<n>MISC3"
    "ERR<n>PFGCDN"
    "ERR<n>PFGCTL"
    "ERR<n>PFGF"
    "ERR<n>STATUS"
)

# The list as the bundler takes it, comma separated.
ignored_regs_list="$(
    IFS=,
    echo "${ignored_regs[*]}"
)"

# Files the bundler produces, and the digests they are expected to have.
bundled=(
    "features.asl a2e00863f4467e5a32cf3c8c17d313859b609f879bfdcdcb8c83964111d53b20"
    "all_system_registers.asl 211db104ec2f5ae099695f398fc0dd3e63cd3e8e4c00b40fbd670100db4a8ac2"
    "shared_pseudocode.asl 6b77aa6ff5e22b1f667d76573402db44158b4888c7d7b81991f37741d1c4642c"
    "type-checking-implementations.asl 1eaf75140130bfb623cb1a5c6f33532c11d356b1463297b40630109b08c516ad"
    "pmu_event_types.asl 584e507c5ed323663f87c39508383440c57851d57443788a6a3351fa1ac36625"
    "trbmpam_el1.asl 0d41445bd7e9e47593bf9807fd727e4aa8bb3dc1b5306bcd4220ff2f05991533"
)

# Names of bundled files that are missing or do not match their digest.
function bundled_mismatches() {
    local entry name sha256 path actual

    for entry in "${bundled[@]}"; do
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

# Scratch space, holding the per-instruction file and the bundler's build tree.
mkdir -p "${BIASM_TMP_DIR}"
scratch="$(mktemp -d --tmpdir="${BIASM_TMP_DIR}" aslbundle.XXXXXX)"
trap 'rm -rf "${scratch}"' EXIT

# Generate the per-instruction file before deciding whether to bundle.
#
# Generating costs seconds where type checking the result costs minutes, so it
# is cheap to produce first and compare against what is already on disk.
log_info "generating ${instructions}"
cargo run --quiet --bin aslgen -- --mra-path "${BIASM_ISA_DATA_PATH}" \
    >"${scratch}/${instructions}"

# Stamp file recording what produced the bundle.
#
# Everything deciding what the bundle holds is listed here, so that editing any
# of it invalidates the bundle the way bumping a pin does.
stamp="${BIASM_ASL_DIR}/.generated"
deciding=(
    "herdtools7=${BIASM_HERDTOOLS7_SHA}"
    "release=${BIASM_SPEC_RELEASE}"
    "ignored=${ignored_regs_list}"
)
stamp_content="${deciding[*]}"

# Skip if the bundle came from the current pins, matches its digests, and
# already holds the file we just generated.
#
# Comparing that file is what makes editing aslgen invalidate the bundle, as
# bumping a pin does. Its output is deterministic, so the bytes can be
# compared directly.
if [[ -f "${stamp}" && "$(cat "${stamp}")" == "${stamp_content}" ]] &&
    [[ -z "$(bundled_mismatches)" ]] &&
    cmp --silent "${scratch}/${instructions}" "${BIASM_ASL_DIR}/${instructions}"; then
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

# The bundler's build tree, and our file where it would have written its own.
build_dir="${scratch}/build"
mkdir -p "${build_dir}"
cp -a "${pseudocode_dir}/." "${build_dir}/"
cp "${scratch}/${instructions}" "${build_dir}/${instructions}"

# Stage the pinned data under the names the bundler expects.
#
# This both ensures we use the same version of the MRA, and prevents duplicate
# data downloads. Stage only the extracted directories, never the archives:
# with an archive present make unpacks it over the staged directory, because
# extraction preserves archive mtimes and so the directory looks older.
#
# The bundler names the features file by its place inside the archive
# directory, so it is staged there rather than at the top of the build tree.
features_dir="AARCHMRS_A_profile_FAT-${BIASM_SPEC_RELEASE}"
features="${features_dir}/Features.json"

staged=(
    "${BIASM_ISA_SPEC_NAME}"
    "${BIASM_SYSREG_SPEC_NAME}"
    "${features}"
)
ln -sfn "${BIASM_ISA_DATA_PATH}" "${build_dir}/${BIASM_ISA_SPEC_NAME}"
ln -sfn "${BIASM_SYSREG_DATA_PATH}" "${build_dir}/${BIASM_SYSREG_SPEC_NAME}"
mkdir -p "${build_dir}/${features_dir}"
ln -sfn "${BIASM_AARCHMRS_DATA_PATH}/Features.json" "${build_dir}/${features}"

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
# to be remade, and neither is the file we generated in place of the
# bundler's.
old_files=("--old-file=${instructions}")
for name in "${staged[@]}"; do
    old_files+=("--old-file=${name}")
done

LC_ALL=C make -C "${build_dir}" type-check \
    ASLREF="${BIASM_ASLREF_PATH}" \
    BUNDLER_JOBS="--jobs 1" \
    IGNORE_REGS="${ignored_regs_list}" \
    "${old_files[@]}"

# Copy out exactly the files aslref type-checks together.
rm -rf "${BIASM_ASL_DIR}"
mkdir -p "${BIASM_ASL_DIR}"
cp "${build_dir}/${instructions}" "${BIASM_ASL_DIR}/"
for entry in "${bundled[@]}"; do
    read -r name _ <<<"${entry}"
    cp "${build_dir}/${name}" "${BIASM_ASL_DIR}/"
done

# Check what we produced against the expected digests.
#
# An error under continuous integration and a warning locally, so that a
# deliberate bump of the data or herdtools7 pin does not block the local loop.
mismatched="$(bundled_mismatches)"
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
