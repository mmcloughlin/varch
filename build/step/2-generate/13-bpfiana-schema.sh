#!/usr/bin/env bash

# Generate the BPF instruction registry schema from the registry XML.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh

# Generate the registry schema from the pinned registry XML.
cargo run --quiet --bin xmlschema -- \
    --rename type=ty \
    "${VARCH_BPF_REGISTRY_PATH}" \
    >arch/bpf/iana/src/schema.rs

# Format generated code.
cargo fmt -- arch/bpf/iana/src/schema.rs
