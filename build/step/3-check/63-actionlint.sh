#!/usr/bin/env bash

# Lint GitHub Actions workflows.

set -euo pipefail
shopt -s inherit_errexit

actionlint
