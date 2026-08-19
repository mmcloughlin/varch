#!/usr/bin/env bash

# Run clippy lints.

set -euo pipefail
shopt -s inherit_errexit

cargo clippy --all-targets --all-features -- --deny warnings
