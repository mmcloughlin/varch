#!/usr/bin/env bash

set -euo pipefail

# Setup.
script_directory=$(cd $(dirname ${BASH_SOURCE[0]}) && pwd)
lib_directory="${script_directory}/lib"
steps_directory="${script_directory}/step"

source "${lib_directory}/lib.sh"

# Run steps.
for step in "${steps_directory}"/*.sh; do
    name=$(basename "${step}")
    begin_group "${name}"
    "${step}"
    end_group
done
