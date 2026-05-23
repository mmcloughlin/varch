#!/usr/bin/env bash

# Lint workspace dependencies with cargo deny.

set -euo pipefail

cargo deny check
