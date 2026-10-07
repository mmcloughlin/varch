# bidir

Trait vocabulary for verified bidirectional mappings and their properties.

## Layout

- `src/lib.rs` - trait definitions for mappings and properties.
- `src/rev.rs` - reversed mapping.
- `src/then.rs` - sequential composition, and the stability properties of its
  second mapping.

## Rules

- **Properties are minimal and composable.** Each is its own trait, so a
  mapping claims exactly what it can prove and a caller asks for exactly what
  it needs.
- **Properties come in mirror pairs.** Each states one direction; its twin is
  the same claim with the ends swapped, so adding one means adding both.
