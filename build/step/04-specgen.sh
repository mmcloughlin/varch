#!/usr/bin/env bash

set -euo pipefail

script_directory=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
source "${script_directory}/../lib/config.sh"

# Derive isaspec from the AARCHMRS data.
cargo run --quiet --bin specgen -- \
    --aarchmrs "${BIASM_AARCHMRS_DATA_PATH}" \
    > isaspec/spec.json
