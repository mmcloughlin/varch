#!/usr/bin/env bash

# Download and stage the BPF instruction set sources.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh
source build/lib/lib.sh

# Clean workspace.
rm -rf "${VARCH_BPF_DATA_DIR}"
mkdir -p "${VARCH_BPF_DATA_DIR}"

# IANA BPF Instructions registry.
stage_file "${VARCH_BPF_REGISTRY_URL}" "${VARCH_BPF_REGISTRY_SHA256}" "${VARCH_CACHE_DIR}" "${VARCH_BPF_REGISTRY_PATH}"
[[ -f "${VARCH_BPF_REGISTRY_PATH}" ]]

# RFC 9669, defining the instruction set the registry lists.
stage_file "${VARCH_BPF_RFC_XML_URL}" "${VARCH_BPF_RFC_XML_SHA256}" "${VARCH_CACHE_DIR}" "${VARCH_BPF_RFC_XML_PATH}"
[[ -f "${VARCH_BPF_RFC_XML_PATH}" ]]

# RFC 9669 in text form, for reference rather than parsing.
stage_file "${VARCH_BPF_RFC_TEXT_URL}" "${VARCH_BPF_RFC_TEXT_SHA256}" "${VARCH_CACHE_DIR}" "${VARCH_BPF_RFC_TEXT_PATH}"
[[ -f "${VARCH_BPF_RFC_TEXT_PATH}" ]]
