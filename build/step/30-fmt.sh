#!/usr/bin/env bash

# Check formatting.

set -euo pipefail

cargo fmt --check
shfmt --diff .
