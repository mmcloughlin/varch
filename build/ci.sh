#!/usr/bin/env bash

# Run the build under CI.

set -euo pipefail
shopt -s inherit_errexit

cd "$(dirname "${BASH_SOURCE[0]}")/.."

exec env CI=true build/build.sh
