#!/usr/bin/env bash

# Download and stage the BPF conformance suite.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh
source build/lib/lib.sh

# Early exit if already staged. Use a stamp file to track completion.
stamp="${VARCH_BPF_CONFORMANCE_DIR}/.staged"
if [[ -f "${stamp}" ]]; then
    log_info "bpf_conformance already staged"
    exit 0
fi

# Fetch and extract the pinned suite.
archive="$(fetch_file \
    "https://github.com/Alan-Jowett/bpf_conformance/archive/${VARCH_BPF_CONFORMANCE_SHA}.tar.gz" \
    "${VARCH_BPF_CONFORMANCE_SHA256}" \
    "${VARCH_CACHE_DIR}")"
extract_archive "${archive}" "${VARCH_BPF_CONFORMANCE_SRC}" 1
[[ -d "${VARCH_BPF_CONFORMANCE_SRC}/tests" ]]

touch "${stamp}"
