#!/usr/bin/env bash

# Generate the AARCHMRS instructions schema from JSON Schema.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh

# Generate the AARCHMRS instructions schema from the JSON Schema.
cargo run --quiet --bin mrsschema -- \
    --entry "${VARCH_AARCHMRS_DATA_PATH}/schema/Instruction/Instructions.json" \
    --schema-root "${VARCH_AARCHMRS_DATA_PATH}/schema" \
    --rename _meta=meta \
    --rename _type=kind \
    >arch/aarch64/aarchmrs/src/instructions.rs

# Format generated code.
cargo fmt -- arch/aarch64/aarchmrs/src/instructions.rs
