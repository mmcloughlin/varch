#!/usr/bin/env bash

# Build specgen's LLVM IR-dump tool.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh

# Build the tool.
#
# Always build on every run, since Make does not detect an LLVM update.
make -C arch/aarch64/specgen/tools/ir/llvm --always-make
