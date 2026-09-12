#!/usr/bin/env bash

# Generate the MRA schema from the ISA XML data.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh

# Generate the MRA schema from the ISA XML data.
cargo run --quiet --bin xmlschema -- \
    --rename type=ty \
    --rename box=bit_field \
    "${BIASM_ISA_DATA_PATH}" \
    >arch/aarch64/mra/src/schema.rs

# Format generated code.
cargo fmt -- arch/aarch64/mra/src/schema.rs
