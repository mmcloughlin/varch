# bpf-specgen

Derives the BPF instruction table from the IANA registry and RFC 9669.

## Layout

- `src/layout.rs` - where each field of a basic instruction sits in
  the word.
- `src/name.rs` - what an instruction is called.
- `tests/names.rs` - the names the join gives the registry's rows.
- `tests/common/` - shared access to the registry and the document.

## Rules

- **The registry says what exists; the document says what it is called.**
  The registry names no instruction, and RFC 9669's triple of code,
  source and class does, so an entry is `ADD_X_ALU64`. Where a triple
  is not unique the registry supplies the discriminant and the name
  carries it fused to the operation: the sign-extending moves differ
  only by the offset they pin, so they are `MOVSX8_X_ALU64` and its
  siblings.
- **The layout is hand-written from the document's figures.**
  A wrong position is wrong for every entry at once and no proof
  downstream catches it, so the module reproduces the figures it was
  read from and says once how it read them, as a little-endian host
  reads the bytes.
- **Classification stops at the arithmetic classes.**
  The join names a row through the tables `bpfrfc` declares, and the
  byte swaps, jumps, loads and stores each need one it does not yet.
  Widening is a change to which classes are named and which table
  supplies the operation, not to the work per row.
