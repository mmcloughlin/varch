#!/usr/bin/env bash

# Verify bidsl example outputs with verus.

set -euo pipefail
shopt -s inherit_errexit
shopt -s nullglob

workdir=$(mktemp -d)
trap 'rm -rf "${workdir}"' EXIT

for source in bidsl/example/*.rs; do
    verus "${source}" --crate-type lib --out-dir "${workdir}"
done
