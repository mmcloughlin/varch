# aarch64-specgen

Derives the AArch64 ISA specification from the MRA.

## Layout

- `src/classify.rs` - classification: heuristics that sort operands into
  our own taxonomy, the word's layout, and what fills each field.
- `src/convert.rs` - convert MRA values into isaspec's types.
- `src/decode_tree.rs` - derive the decode tree from MRA encoding index.
- `src/generator.rs` - generate ISA specification from classified operands.
- `src/mapping.rs` - the bidsl mappings between an entry's IR and its
  encoding.
- `src/prose.pest` - grammar for the MRA prose that is read as data.
- `src/prose.rs` - parser for the MRA prose that is read as data.
- `mappings/` - the register mappings, written by hand.
- `tools/` - reference points for the IR's design: how other toolchains
  represent a decoded instruction.

## Rules

- **Defensive checks surface MRA drift.**
  A heuristic checks what it assumes against the corpus and fails
  loudly on a release that breaks it, rather than falling back.
- **Validate at the most general level possible.**
  A check any target could use goes in `isaspec`, `bidsl` or `asmgen`;
  one specific to the MRA is made here, under the rule above.
