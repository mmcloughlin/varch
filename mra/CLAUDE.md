# MRA

Typed access to the Arm Machine Readable Architecture XML.

## Layout

- `src/encodedin.pest` - pest grammar for the `encodedin` attribute.
- `src/encodedin.rs` - typed `EncodedIn` AST and parser for the `encodedin` attribute.
- `src/schema.rs` - generated Rust types for deserializing the MRA XML.
- `src/spec.rs` - consumer-facing typed view of the MRA contents.
- `src/xml.rs` - loads MRA XML files into schema types.
- `tests/integration.rs` - integration tests of the spec layer against the real MRA data.

## Rules

- **`schema.rs` is generated; do not hand-edit.**
  `xmlschema` regenerates it from sample XML.
  Schema changes mean editing `xmlschema`, not its output.
- **`spec.rs` is the consumer-facing view; no heuristics.**
  Typed mirrors of schema content, constructed via `TryFrom<&schema::X>`.
  Classification and extraction logic belong in specgen, not here.
- **Lift fields on demand.**
  A spec-layer field exists because a consumer needs it.
  Defer speculative surfacing until a concrete use case arrives.
- **Faithful representation once lifted.**
  Within the lifted scope, reflect the schema's meaningful structure.
  Don't reduce a multi-field tag to a single value when more is available
  and a consumer might reasonably want it.
- **Lift prose as a typed tree, not a string.**
  Rich text (intros, descriptions) becomes the `Prose` block/inline
  model, tagging the markup that occurs and bailing on the rest.
  Consumers needing plain text call `text()`. Reuse `Prose` across
  owners; never flatten prose to a `String` field or encode markup
  into a string.
  Pseudocode has its own span model, `Pseudocode`, because its markup
  names declarations rather than document sections.
- **Rename schema jargon at the spec layer.**
  Abbreviated schema attribute names (e.g. `enclist`) become clearer
  Rust-style names (e.g. `encoding_names`) on the consumer-facing view.
  The schema mirrors the XML literally; the spec view does not.
- **Constant-string conventions get typed markers.**
  Fixed XML labels become typed enum variants, not raw strings:
  `BitSetting` translates "0", "1", "(0)", "Z" and friends;
  `Case::Reserved` captures the "RESERVED" label in valuetable rows.
  Open-set string columns stay as `String` for higher layers to classify.
- **Defensive bails surface spec drift.**
  Conversion uses `anyhow::Context` and `bail!` to fail loudly on unexpected shapes.
  Known invariants (e.g. a constant-valued attribute) are explicit bails, not silent assumptions.
- **Drop fields redundant with already-surfaced data.**
  When a value is exposed through another path, don't lift it twice.
  Consumers read it from the existing location.
