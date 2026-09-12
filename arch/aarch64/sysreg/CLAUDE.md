# System registers

Typed access to the Arm system register XML.

## Layout

- `src/schema.rs` - generated Rust types for deserializing the system
  register XML.
- `src/xml.rs` - loads system register XML files into schema types.
- `tests/integration.rs` - integration tests against the real system
  register data.

## Rules

- **`schema.rs` is generated; do not hand-edit.**
  `xmlschema` regenerates it from the release XML.
  Schema changes mean editing `xmlschema`, not its output.
- **Lift on demand.**
  Loader entry points and any future spec layer exist because a
  consumer needs them. Defer speculative surfacing until a concrete
  use case arrives; the mra crate's `spec.rs` is the model when one
  does.
- **Document types are the release's only index.**
  Nothing in the data lists its own contents, so files are found by
  the type they declare, never by hardcoded filename.
- **Defensive bails surface spec drift.**
  Loading uses `anyhow::Context` and fails loudly on unexpected
  shapes, such as an index entry naming no register file.
