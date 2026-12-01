#!/usr/bin/env bash

# Report machine information.

set -euo pipefail
shopt -s inherit_errexit

fastfetch --config none --pipe --logo none \
    --structure OS:Kernel:CPU:Memory:Disk
