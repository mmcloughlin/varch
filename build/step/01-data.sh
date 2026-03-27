#!/usr/bin/env bash

set -euo pipefail

script_directory=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
source "${script_directory}/../lib/config.sh"

# Workspace setup.
rm -rf "${BIASM_DATA_DIR}"
mkdir -p "${BIASM_DATA_DIR}"

# Download data files.
function download_data() {
    local name="${1}"
    local dir="${2}"
    local base="${3}"
    local sha256="${4}"

    archive="${base}.tar.gz"
    url="https://developer.arm.com/-/cdn-downloads/permalink/${dir}/${archive}"

    path="${BIASM_DATA_DIR}/${name}"
    rm -rf "${path}"
    mkdir -p "${path}"
    (
        cd "${path}"
        wget --quiet "${url}"
        echo "${sha256}  ${archive}" | sha256sum --check --quiet
        tar -xzf "${archive}"
    )
}

# ISA XML specification.
download_data "${BIASM_ISA_DATA_NAME}" "Exploration-Tools-A64-ISA/ISA_A64" "${BIASM_ISA_SPEC_NAME}" "${BIASM_ISA_SPEC_SHA256}"
[[ -d "${BIASM_ISA_DATA_PATH}" ]]
