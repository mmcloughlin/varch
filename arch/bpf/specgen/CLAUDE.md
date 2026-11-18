# bpf-specgen

Derives the BPF ISA specification from the standards: the IANA registry
and RFC 9669.

## Layout

- `src/decode_tree.rs` - the decode tree derived from the entries.
- `src/layout.rs` - field layout for BPF instruction encoding.
- `src/mapping.rs` - the bidsl mappings between an entry's IR and its
  encoding.
- `src/naming.rs` - determines instruction names from registry and RFC
  tables.
- `src/spec.rs` - the ISA specification derived from the standards.
- `src/standards.rs` - the standards the specification is derived
  from.
- `src/transcribed.rs` - instructions RFC 9669 defines outside its
  appendix, transcribed from its text.
- `src/main.rs` - generates the ISA specification from the standards.
- `tests/spec.rs` - the ISA specification derived from the pinned
  standards.

## Rules

- **Names are the RFC's triple, made unique where instructions share one.**
  `{ADD, X, ALU64}` is `ADD_X_ALU64`. Where instructions share a triple, the
  operation carries the value that differs: the offset in `MOVSX8_X_ALU64`,
  the source register in `CALL1_K_JMP`.
- **Everything comes from the standards.** Never copy from an assembler.
- **Extract structured data; transcribe prose.** Read the registry and the
  RFC's tables, and transcribe what only the prose says rather than parse it.
