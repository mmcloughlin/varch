# isaspec

Canonical definition of the target-agnostic intermediate format
describing instruction encodings and their IR shapes.

## Layout

- `src/lib.rs` - the typed schema.
- `spec.json` - committed reference instance of the format.
- `tests/spec.rs` - roundtrip test against `spec.json`.

## Rules

- **All schema types reject unknown fields.**
    Every serde-derived type carries `#[serde(deny_unknown_fields)]`.
    Drift in producer or consumer surfaces immediately rather than
    silently dropping data.
