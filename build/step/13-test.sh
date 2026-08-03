#!/usr/bin/env bash

# Run the test suite.

set -euo pipefail

source build/lib/config.sh

cargo test --all-features
