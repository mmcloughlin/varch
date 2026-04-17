#!/usr/bin/env bash

set -euo pipefail

script_directory=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
source "${script_directory}/../lib/config.sh"

export BIASM_ISA_DATA_PATH
export BIASM_AARCHMRS_DATA_PATH

cargo test
