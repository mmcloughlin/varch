# BPF instruction set RFC

Typed access to RFC 9669, the BPF instruction set specification.

## Layout

- `src/schema.rs` - generated Rust types for deserializing the RFC XML.
- `src/spec.rs` - consumer-facing typed view of the document's tables.
- `src/xml.rs` - loads the RFC XML into schema types.
- `tests/integration.rs` - integration tests against the pinned RFC.

## Rules

- **`schema.rs` is generated; do not hand-edit.**
  `xmlschema` regenerates it from the pinned RFC XML.
  Schema changes mean editing `xmlschema`, not its output.
- **A table is declared, not hand-written.**
  `tables!` maps a table's caption and column headings onto a Rust
  type and an accessor on `Document`. Another table is another
  declaration.
- **Classification belongs downstream.**
  This crate mirrors the document's tables and stops there. Joining a
  registry row to a naming table, or deciding what a field means to an
  assembler, is the generator's work.
- **Defensive bails surface drift.**
  Conversion uses `anyhow::Context` and `bail!` to fail loudly on a
  shape the document has not shown before.
