# isaspec

Canonical definition of the target-agnostic intermediate format
describing instruction encodings and their IR shapes.

## Layout

- `src/lib.rs` - the typed schema.
- `src/store.rs` - a specification as stored on disk.
- `tests/spec.rs` - roundtrip test against each target's generated ISA
  specification.

## Rules

- **All schema types reject unknown fields.**
  Every serde-derived type carries `#[serde(deny_unknown_fields)]`.
  Drift in producer or consumer surfaces immediately rather than
  silently dropping data.
- **The instruction word width is stated once, on the module.**
  Entries, segments and consumers do not restate or assume it.
