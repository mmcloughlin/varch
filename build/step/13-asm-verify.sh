#!/usr/bin/env bash

# Verify the asm crate with verus.

set -euo pipefail

cargo verus verify -p asm -- --no-cheating
