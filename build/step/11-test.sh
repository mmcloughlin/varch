#!/usr/bin/env bash

# Run the test suite.

set -euo pipefail

source build/lib/config.sh

export BIASM_ISA_DATA_PATH
export BIASM_AARCHMRS_DATA_PATH
export BIASM_AARCH64_SPEC_PATH

cargo test --all-features
