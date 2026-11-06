#!/usr/bin/env bash

# Lint workspace dependencies with cargo deny.

set -euo pipefail
shopt -s inherit_errexit

# Check dependency policy.
#
# Advisories are not checked in the build. The advisory database is constantly
# updated, so it can cause the build to fail with no changes to the code itself.
cargo deny check bans licenses sources
