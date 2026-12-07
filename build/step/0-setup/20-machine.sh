#!/usr/bin/env bash

# Report machine information.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh

# Fastfetch options.
options=(--config none --structure OS:Kernel:CPU:Memory:Swap:Disk)

# Print the report.
fastfetch "${options[@]}" --pipe --logo none

# Save the report as JSON.
mkdir -p "${BIASM_REPORTS_DIR}"
fastfetch "${options[@]}" --format json >"${BIASM_REPORTS_DIR}/machine.json"
