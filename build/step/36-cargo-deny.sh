#!/usr/bin/env bash

# Check dependency licenses and ban duplicate versions.

set -euo pipefail

cargo deny --all-features check licenses bans
