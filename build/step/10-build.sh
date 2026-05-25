#!/usr/bin/env bash

# Build the workspace.

set -euo pipefail

cargo build --all-features
