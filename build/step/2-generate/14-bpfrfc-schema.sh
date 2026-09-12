#!/usr/bin/env bash

# Generate the RFC 9669 schema from the RFC XML.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh

# Generate the RFC schema from the pinned RFC XML.
#
# Two of the document's tags are named with Rust keywords and are renamed
# so the generated code compiles.
cargo run --quiet --bin xmlschema -- \
    --rename type=ty \
    --rename abstract=summary \
    "${BIASM_BPF_RFC_XML_PATH}" \
    >arch/bpf/rfc/src/schema.rs

# Format generated code.
cargo fmt -- arch/bpf/rfc/src/schema.rs
