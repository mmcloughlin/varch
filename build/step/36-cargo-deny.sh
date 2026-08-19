#!/usr/bin/env bash

# Lint workspace dependencies with cargo deny.

set -euo pipefail
shopt -s inherit_errexit

cargo deny check
