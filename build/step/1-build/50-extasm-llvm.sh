#!/usr/bin/env bash

# Build and install extasm's LLVM driver.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh

# Build the driver and install it in the checkout's prefix.
#
# Always build on every run, since Make does not detect an LLVM update.
make -C extasm/tools/llvm --always-make PREFIX="${BIASM_PREFIX}" install
