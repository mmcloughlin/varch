#!/usr/bin/env bash

# Run the test suite.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh

cargo test --all-features
