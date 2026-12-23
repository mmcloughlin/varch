#!/usr/bin/env bash

# Download and stage Arm ISA data archives.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh
source build/lib/lib.sh

# Clean workspace.
rm -rf "${VARCH_AARCH64_DATA_DIR}"

# Download a data archive from the Arm CDN and stage its contents.
function download_data() {
    local name="${1}"
    local dir="${2}"
    local base="${3}"
    local sha256="${4}"

    local url="https://developer.arm.com/-/cdn-downloads/permalink/${dir}/${base}.tar.gz"

    local archive
    archive="$(fetch_file "${url}" "${sha256}" "${VARCH_CACHE_DIR}")"
    extract_archive "${archive}" "${VARCH_AARCH64_DATA_DIR}/${name}"
}

# ISA XML specification.
download_data "${VARCH_ISA_DATA_NAME}" "Exploration-Tools-A64-ISA/ISA_A64" "${VARCH_ISA_SPEC_NAME}" "${VARCH_ISA_SPEC_SHA256}"
[[ -d "${VARCH_ISA_DATA_PATH}" ]]

# AARCHMRS JSON specification.
download_data "${VARCH_AARCHMRS_DATA_NAME}" "Exploration-Tools-OS-Machine-Readable-Data/AARCHMRS_BSD" "${VARCH_AARCHMRS_SPEC_NAME}" "${VARCH_AARCHMRS_SPEC_SHA256}"
[[ -d "${VARCH_AARCHMRS_DATA_PATH}" ]]

# AARCHMRS features JSON specification.
download_data "${VARCH_FEATURES_DATA_NAME}" "Exploration-Tools-Arm-Architecture-Features/AARCHMRS" "${VARCH_FEATURES_SPEC_NAME}" "${VARCH_FEATURES_SPEC_SHA256}"
[[ -d "${VARCH_FEATURES_DATA_PATH}" ]]

# System register XML specification.
download_data "${VARCH_SYSREG_DATA_NAME}" "Exploration-Tools-Arm-Architecture-System-Registers/SysReg" "${VARCH_SYSREG_SPEC_NAME}" "${VARCH_SYSREG_SPEC_SHA256}"
[[ -d "${VARCH_SYSREG_DATA_PATH}" ]]
