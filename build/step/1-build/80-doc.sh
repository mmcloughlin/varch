#!/usr/bin/env bash

# Generate the workspace documentation.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh

build/doc/verusdocgen
