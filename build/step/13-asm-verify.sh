#!/usr/bin/env bash

# Verify the asm crate with verus.

set -euo pipefail

# focus verifies asm alone, so --no-cheating constrains asm, not vstd.
cargo verus focus -p asm -- --no-cheating

# verify covers asm with its dependencies under default settings.
cargo verus verify -p asm
