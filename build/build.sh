#!/usr/bin/env bash

# Run all build steps in order.

set -euo pipefail
shopt -s inherit_errexit
shopt -s nullglob

cd "$(dirname "${BASH_SOURCE[0]}")/.."

source build/lib/config.sh
source build/lib/lib.sh

# Start the build.
buildtool record build-start

# Run the steps until one fails.
status=0
for step in build/step/*/*.sh; do
    name="${step#build/step/}"
    begin_group "${name}"
    buildtool run "${name}" -- "${step}" || status=$?
    end_group
    if ((status != 0)); then
        break
    fi
done

# End the build.
buildtool record build-end "${status}"
exit "${status}"
