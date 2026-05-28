#!/usr/bin/env bash

# Lint that rust-toolchain.toml and the vstd pin match the installed verus.

set -euo pipefail

build/lint/verusversionlint
