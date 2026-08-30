# bidir

Trait vocabulary for verified bidirectional mappings and the properties they
may satisfy.

The crate holds two vocabularies at once. The root has the older asymmetric set,
where a mapping is a property of the type it encodes, and it keeps every
consumer because the assembler runs on it. The `mapping` module has the
symmetric replacement, where a mapping is a type of its own with `Left` and
`Right` as associated types, and nothing consumes it yet. The two sit under
different paths so neither has to be renamed to make room, and collapse into
one once the assembler moves.

## Layout

- `src/mapping.rs` - a mapping as a symmetric type with two ends, and the
  preferred representations of each.

## Rules

- **Properties are minimal and composable.** A law is its own trait, so a
  mapping claims exactly what it can prove and a caller asks for exactly what
  it needs.
- **Laws come in mirror pairs.** Each states one direction, and its twin is the
  same claim with the ends swapped, so adding a law means adding both.
