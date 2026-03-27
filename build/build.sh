#!/usr/bin/env bash

set -euo pipefail

# Setup.
script_directory=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
steps_directory="${script_directory}/step"

source "${script_directory}/lib/lib.sh"

cd "${script_directory}/.."

# Run steps.
for step in "${steps_directory}"/*.sh; do
    name=$(basename "${step}")
    begin_group "${name}"
    "${step}"
    end_group
done
