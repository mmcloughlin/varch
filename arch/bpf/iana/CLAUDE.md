# BPF instruction registry

Typed access to the IANA BPF Instructions registry.

## Layout

- `src/notation.pest` - pest grammar for the descriptions.
- `src/notation.rs` - syntax tree for the descriptions' pseudocode.
- `src/notation/parse.rs` - parse a description into the syntax tree.
- `src/notation/print.rs` - print the syntax tree as a description.
- `src/schema.rs` - generated Rust types for deserializing the
  registry XML.
- `src/spec.rs` - consumer-facing typed view of the registry contents.
- `src/xml.rs` - loads the registry XML into schema types.
- `tests/integration.rs` - integration tests against the pinned
  registry.

## Rules

- **`schema.rs` is generated; do not hand-edit.**
  `xmlschema` regenerates it from the pinned registry XML.
  Schema changes mean editing `xmlschema`, not its output.
- **One record type covers two sub-registries.**
  Conformance groups and instructions both use `<record>`, and the
  schema keys types by tag name, so their fields merge and most become
  optional. Selecting a sub-registry by `id` and requiring the fields
  its own records carry is the spec layer's job.
- **`spec.rs` is the consumer-facing view; no heuristics.**
  Typed mirrors of schema content, constructed via
  `TryFrom<&schema::X>`. Classification belongs downstream.
- **Lift fields on demand, and drop what never varies.**
  A spec-layer field exists because a consumer needs it. A field
  holding one value across the whole registry distinguishes nothing:
  assert it and leave it in the schema layer.
- **Defensive bails surface registry drift.**
  Conversion uses `anyhow::Context` and `bail!` to fail loudly on a
  shape the registry has not shown before.
