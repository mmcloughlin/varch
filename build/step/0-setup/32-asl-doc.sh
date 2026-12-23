#!/usr/bin/env bash

# Download Arm's ASL documents.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh
source build/lib/lib.sh

# Clean workspace.
rm -rf "${VARCH_DOC_DIR}"
mkdir -p "${VARCH_DOC_DIR}"

# Download a document from the Arm documentation service and stage it under
# a stable name.
function download_document() {
    local resource_id="${1}"
    local sha256="${2}"
    local path="${3}"

    local url="https://documentation-service.arm.com/static/${resource_id}"

    stage_file "${url}" "${sha256}" "${VARCH_CACHE_DIR}" "${path}"
}

# The ASL Reference, which defines the language.
download_document "${VARCH_ASL_REFERENCE_RESOURCE_ID}" "${VARCH_ASL_REFERENCE_SHA256}" "${VARCH_ASL_REFERENCE_PATH}"
[[ -f "${VARCH_ASL_REFERENCE_PATH}" ]]

# The ASL Readers' Guide, an informal guide to the pseudocode.
download_document "${VARCH_ASL_READERS_GUIDE_RESOURCE_ID}" "${VARCH_ASL_READERS_GUIDE_SHA256}" "${VARCH_ASL_READERS_GUIDE_PATH}"
[[ -f "${VARCH_ASL_READERS_GUIDE_PATH}" ]]
