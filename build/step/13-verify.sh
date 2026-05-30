#!/usr/bin/env bash

# Verify every verus-enabled crate in the workspace.

set -euo pipefail

# Verify workspace crates, no cheating.
cargo verus focus --workspace -- --no-cheating

# Full verification, including dependencies.
cargo verus verify --workspace
