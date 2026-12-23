#!/usr/bin/env bash

# Generate the BPF ISA specification from the registry and RFC 9669.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh

cargo run --quiet --bin bpf-specgen -- \
    --registry-path "${VARCH_BPF_REGISTRY_PATH}" \
    --rfc-path "${VARCH_BPF_RFC_XML_PATH}" \
    --spec-dir "${VARCH_BPF_SPEC_DIR}"
