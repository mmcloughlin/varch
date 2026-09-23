# asmgen

Generates an assembler/disassembler from an ISA specification.

## Layout

- `macros/` - macros that instantiate a verified assembler from asmgen's
  output.
- `src/emit.rs` - emits the asm crate's source tree.
- `src/synthesize.rs` - synthesizes types from isaspec.
