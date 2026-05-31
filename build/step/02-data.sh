#!/usr/bin/env bash

# Download and stage Arm ISA data archives.

set -euo pipefail

source build/lib/config.sh
source build/lib/lib.sh

# Workspace setup.
if [[ -z "${BIASM_WORK_DIR:-}" ]]; then
    log_error "BIASM_WORK_DIR must be set to a non-empty path"
    exit 1
fi

if [[ ! -d "${BIASM_WORK_DIR}" ]]; then
    log_error "working directory does not exist: ${BIASM_WORK_DIR}"
    log_notice "create it before building, e.g.: mkdir -p \"${BIASM_WORK_DIR}\""
    exit 1
fi

rm -rf "${BIASM_DATA_DIR}"
mkdir -p "${BIASM_DATA_DIR}"
mkdir -p "${BIASM_CACHE_DIR}"

# Verify that a file matches an expected SHA256 hash.
function check_sha256() {
    local path="${1}"
    local sha256="${2}"
    echo "${sha256}  ${path}" | sha256sum --check --quiet
}

# Download a data archive, using a hash-addressed cache.
function download_data() {
    local name="${1}"
    local dir="${2}"
    local base="${3}"
    local sha256="${4}"

    local archive="${base}.tar.gz"
    local url="https://developer.arm.com/-/cdn-downloads/permalink/${dir}/${archive}"
    local cached="${BIASM_CACHE_DIR}/${sha256}.tar.gz"

    if [[ -f "${cached}" ]]; then
        echo "using cached archive: ${cached}"
        check_sha256 "${cached}" "${sha256}"
    else
        echo "downloading: ${url}"
        local tmp="${cached}.download"
        wget --quiet --output-document "${tmp}" "${url}"
        check_sha256 "${tmp}" "${sha256}"
        mv "${tmp}" "${cached}"
    fi

    local path="${BIASM_DATA_DIR}/${name}"
    rm -rf "${path}"
    mkdir -p "${path}"
    tar -xzf "${cached}" -C "${path}"
}

# ISA XML specification.
download_data "${BIASM_ISA_DATA_NAME}" "Exploration-Tools-A64-ISA/ISA_A64" "${BIASM_ISA_SPEC_NAME}" "${BIASM_ISA_SPEC_SHA256}"
[[ -d "${BIASM_ISA_DATA_PATH}" ]]

# AARCHMRS JSON specification.
download_data "${BIASM_AARCHMRS_DATA_NAME}" "Exploration-Tools-OS-Machine-Readable-Data/AARCHMRS_BSD" "${BIASM_AARCHMRS_SPEC_NAME}" "${BIASM_AARCHMRS_SPEC_SHA256}"
[[ -d "${BIASM_AARCHMRS_DATA_PATH}" ]]
