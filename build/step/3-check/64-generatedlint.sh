#!/usr/bin/env bash

# Lint that generated files are marked with git attributes.

set -euo pipefail
shopt -s inherit_errexit

build/lint/generatedlint
