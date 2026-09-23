#!/usr/bin/env bash

# Verify every verus-enabled crate in the workspace.

set -euo pipefail
shopt -s inherit_errexit

# Solver tuning for this workspace's proofs.
solver_options=("--smt-option" "smt.dt_lazy_splits=2")

# Verify workspace crates, no cheating.
cargo verus focus --workspace -- --no-cheating --time-expanded "${solver_options[@]}"

# Full verification, including dependencies.
cargo verus verify --workspace -- "${solver_options[@]}"
