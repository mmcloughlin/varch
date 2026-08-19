#!/usr/bin/env bash

# Generate GitHub Copilot instructions from the Claude Code rules.

set -euo pipefail
shopt -s inherit_errexit
shopt -s nullglob

# Remove prior outputs so deleted or renamed rules leave no stale files.
rm -rf .github/instructions
rm -f .github/copilot-instructions.md

rulesync convert --from claudecode --to copilot --features rules

# Normalize generated Markdown; rulesync omits the blank line after frontmatter.
rumdl fmt .github/copilot-instructions.md .github/instructions/*.instructions.md
