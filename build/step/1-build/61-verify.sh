#!/usr/bin/env bash

# Verify every verus-enabled crate in the workspace.

set -euo pipefail
shopt -s inherit_errexit

# Verify workspace crates, no cheating.
cargo verus focus --workspace -- --no-cheating --time-expanded

# Full verification, including dependencies.
cargo verus verify --workspace
