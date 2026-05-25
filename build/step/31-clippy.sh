#!/usr/bin/env bash

# Run clippy lints.

set -euo pipefail

cargo clippy --all-targets --all-features -- --deny warnings
