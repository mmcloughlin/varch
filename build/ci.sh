#!/usr/bin/env bash

# Run the build under CI.

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

exec env CI=true build/build.sh
