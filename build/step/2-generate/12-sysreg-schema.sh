#!/usr/bin/env bash

# Generate the system register schema from the system register XML data.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh

# Generate the system register schema from the system register XML data.
cargo run --quiet --bin xmlschema -- \
    --rename type=ty \
    "${BIASM_SYSREG_DATA_PATH}" \
    >sysreg/src/schema.rs

# Format generated code.
cargo fmt -- sysreg/src/schema.rs
