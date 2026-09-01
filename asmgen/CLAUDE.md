# asmgen

Generates an assembler/disassembler from an ISA specification.

## Layout

- `src/emit.rs` - emits the asm crate's source tree.
- `src/synthesize.rs` - synthesizes types from isaspec.

## Rules

- **The supported instruction word width is checked, not assumed.**
  Widening the emitted literals means moving the gate, not deleting it.
