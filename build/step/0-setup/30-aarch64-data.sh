#!/usr/bin/env bash

# Download and stage Arm ISA data archives.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh
source build/lib/lib.sh

# Clean workspace.
rm -rf "${BIASM_AARCH64_DATA_DIR}"

# Download a data archive from the Arm CDN and stage its contents.
function download_data() {
    local name="${1}"
    local dir="${2}"
    local base="${3}"
    local sha256="${4}"

    local url="https://developer.arm.com/-/cdn-downloads/permalink/${dir}/${base}.tar.gz"

    local archive
    archive="$(fetch_file "${url}" "${sha256}" "${BIASM_CACHE_DIR}")"
    extract_archive "${archive}" "${BIASM_AARCH64_DATA_DIR}/${name}"
}

# ISA XML specification.
download_data "${BIASM_ISA_DATA_NAME}" "Exploration-Tools-A64-ISA/ISA_A64" "${BIASM_ISA_SPEC_NAME}" "${BIASM_ISA_SPEC_SHA256}"
[[ -d "${BIASM_ISA_DATA_PATH}" ]]

# AARCHMRS JSON specification.
download_data "${BIASM_AARCHMRS_DATA_NAME}" "Exploration-Tools-OS-Machine-Readable-Data/AARCHMRS_BSD" "${BIASM_AARCHMRS_SPEC_NAME}" "${BIASM_AARCHMRS_SPEC_SHA256}"
[[ -d "${BIASM_AARCHMRS_DATA_PATH}" ]]

# AARCHMRS features JSON specification.
download_data "${BIASM_FEATURES_DATA_NAME}" "Exploration-Tools-Arm-Architecture-Features/AARCHMRS" "${BIASM_FEATURES_SPEC_NAME}" "${BIASM_FEATURES_SPEC_SHA256}"
[[ -d "${BIASM_FEATURES_DATA_PATH}" ]]

# System register XML specification.
download_data "${BIASM_SYSREG_DATA_NAME}" "Exploration-Tools-Arm-Architecture-System-Registers/SysReg" "${BIASM_SYSREG_SPEC_NAME}" "${BIASM_SYSREG_SPEC_SHA256}"
[[ -d "${BIASM_SYSREG_DATA_PATH}" ]]
