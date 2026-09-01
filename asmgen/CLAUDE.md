# asmgen

Generates an assembler/disassembler from an ISA specification.

## Layout

- `src/emit.rs` - emits the asm crate's source tree.
- `src/synthesize.rs` - synthesizes types from isaspec.

## Rules

- **Take the instruction word width from the specification.**
  Do not assume 32 bits.
