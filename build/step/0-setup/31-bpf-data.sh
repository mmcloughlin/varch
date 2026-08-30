#!/usr/bin/env bash

# Download and stage the BPF instruction set sources.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh
source build/lib/lib.sh

# Clean workspace.
rm -rf "${BIASM_BPF_DATA_DIR}"
mkdir -p "${BIASM_BPF_DATA_DIR}"

# IANA BPF Instructions registry.
stage_file "${BIASM_BPF_REGISTRY_URL}" "${BIASM_BPF_REGISTRY_SHA256}" "${BIASM_CACHE_DIR}" "${BIASM_BPF_REGISTRY_PATH}"
[[ -f "${BIASM_BPF_REGISTRY_PATH}" ]]

# RFC 9669, defining the instruction set the registry lists.
stage_file "${BIASM_BPF_RFC_URL}" "${BIASM_BPF_RFC_SHA256}" "${BIASM_CACHE_DIR}" "${BIASM_BPF_RFC_PATH}"
[[ -f "${BIASM_BPF_RFC_PATH}" ]]
