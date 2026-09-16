# bpf-specgen

Derives the BPF instruction table from the IANA registry and RFC 9669.

## Layout

- `src/layout.rs` - where each field of a basic instruction sits in
  the word.
- `src/name.rs` - what an instruction is called.
- `src/spec.rs` - the specification derived from the registry and the
  document.
- `src/main.rs` - generates the ISA specification from the registry
  and the RFC.
- `tests/spec.rs` - the specification derived from the pinned registry
  and document.

## Rules

- **Where the document's triple is not unique, the pinned value is fused
  to the operation.**
  The sign-extending moves differ only by the offset they pin, so
  `{MOVSX, X, ALU64}` at offset 8 is `MOVSX8_X_ALU64`.
- **The layout is read from the document, never from a tool.**
  A position taken from an assembler's tables would make any check
  against that assembler circular, and a wrong position is wrong for
  every entry at once.
