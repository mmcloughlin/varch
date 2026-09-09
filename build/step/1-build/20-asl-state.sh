#!/usr/bin/env bash

# Write ASL for entering the target machine's state.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh

cargo run --quiet --bin aslstate
