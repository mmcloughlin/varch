#!/usr/bin/env bash

# Regenerate bidsl example outputs from their .bi sources.

set -euo pipefail
shopt -s inherit_errexit
shopt -s nullglob

src="bidsl/example/src"
sources=("${src}/mappings"/*.bi)

# Produce intermediate outputs for inspection.
for source in "${sources[@]}"; do
    base="${source%.bi}"
    for ext in json uni props; do
        cargo run --quiet --bin bidsl -- dump "${source}" --output "${base}.${ext}"
    done
done

# Generate Rust code as a crate.
cargo run --quiet --bin bidsl -- generate \
    --out-dir "${src}/mappings" \
    --module-list "${src}/mappings.rs" \
    --extern crate::ordered="${src}/ordered.bi" \
    "${sources[@]}"

# Format generated code.
verusfmt "${src}"/mappings/*.rs
cargo fmt -p bidsl-example
