#!/usr/bin/env bash

# Run all build steps in order.

set -euo pipefail
shopt -s inherit_errexit
shopt -s nullglob

cd "$(dirname "${BASH_SOURCE[0]}")/.."

source build/lib/lib.sh

for step in build/step/*/*.sh; do
    name="${step#build/step/}"
    begin_group "${name}"
    "${step}"
    end_group
done
