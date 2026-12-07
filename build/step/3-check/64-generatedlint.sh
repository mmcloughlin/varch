#!/usr/bin/env bash

# Lint that generated files are marked with git attributes.

set -euo pipefail
shopt -s inherit_errexit

source build/lib/config.sh

generatedlint
