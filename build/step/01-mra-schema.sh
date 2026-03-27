#!/usr/bin/env bash

set -euo pipefail

# Setup.
script_directory=$(cd $(dirname ${BASH_SOURCE[0]}) && pwd)
source "${script_directory}/../lib/config.sh"
cd "${script_directory}/../.."

# Generate the MRA schema from the ISA XML data.
cargo run --quiet --bin xmlschema -- \
    --rustfmt \
    --rename type=ty \
    --rename box=bit_field \
    "${BIASM_ISA_DATA_PATH}"/*.xml \
    > mra/src/schema.rs
