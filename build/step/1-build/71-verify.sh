#!/usr/bin/env bash

# Verify every verus-enabled crate.

set -euo pipefail
shopt -s inherit_errexit

# Verify the workspace and its dependencies.
#
# Verify under strict "no cheating" mode, which prevents use of assumptions or
# external body functions.  Dependencies such as `vstd` do have `assume` and
# `admit`, so we apply the Verus arguments only to workspace crates.  Solver
# options are tuned for this workspace's proofs.
cargo verus verify --workspace --fwd-verus-args-to roots -- \
    --no-cheating \
    --time-expanded \
    --smt-option smt.dt_lazy_splits=2
