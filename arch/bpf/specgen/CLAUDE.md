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
- `src/main.rs` - generates the ISA specification from the standards.
- `tests/spec.rs` - the ISA specification derived from the pinned
  standards.

## Rules

- **Names are the RFC's triple, made unique where rows share one.**
  `{ADD, X, ALU64}` is `ADD_X_ALU64`. Where rows share a triple, the operation
  carries the value that differs: the offset in `MOVSX8_X_ALU64`, the source
  register in `CALL1_K_JMP`.
- **Read everything from the standards; hand-write only the layout.**
  The registry lists the instructions, the RFC names them and places the
  fields. Nothing is copied from an assembler.
