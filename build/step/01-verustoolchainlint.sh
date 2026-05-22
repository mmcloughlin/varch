#!/usr/bin/env bash

# Lint that rust-toolchain.toml matches the verus toolchain.

set -euo pipefail

build/lint/verustoolchainlint
