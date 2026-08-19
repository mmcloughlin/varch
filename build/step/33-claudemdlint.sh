#!/usr/bin/env bash

# Lint CLAUDE.md Layout sections.

set -euo pipefail
shopt -s inherit_errexit

build/lint/claudemdlint
