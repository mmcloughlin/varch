#!/usr/bin/env bash

set -exuo pipefail

# Setup.
script_directory=$(cd $(dirname ${BASH_SOURCE[0]}) && pwd)
lib_directory="${script_directory}/../lib"
repo_directory="${script_directory}/../.."

source "${lib_directory}/config.sh"

# Generate the MRA schema from the ISA XML data.
cargo run --manifest-path "${repo_directory}/Cargo.toml" --bin xmlschema -- \
    --rustfmt \
    --rename type=ty \
    --rename box=bit_field \
    "${BIASM_ISA_DATA_PATH}"/*.xml \
    > "${repo_directory}/mra/src/schema.rs"
