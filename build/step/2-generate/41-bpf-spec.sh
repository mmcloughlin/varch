#!/usr/bin/env bash

# Generate the BPF ISA specification from the registry and RFC 9669.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh

cargo run --quiet --bin bpf-specgen -- \
    --registry-path "${BIASM_BPF_REGISTRY_PATH}" \
    --rfc-path "${BIASM_BPF_RFC_XML_PATH}" \
    --spec-dir "${BIASM_BPF_SPEC_DIR}"
