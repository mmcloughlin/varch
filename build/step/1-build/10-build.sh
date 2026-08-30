#!/usr/bin/env bash

# Build the workspace.

set -euo pipefail
shopt -s inherit_errexit

cargo build --all-features
