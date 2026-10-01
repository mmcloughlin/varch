# aarch64-specgen

Derives the AArch64 ISA specification from the MRA.

## Layout

- `src/asmtemplate.rs` - parser for MRA assembly template notation.
- `src/classify.rs` - heuristics that classify an encoding into our own
  taxonomy.
- `src/convert.rs` - convert MRA values into isaspec's types.
- `src/decode_tree.rs` - derive the decode tree from MRA encoding index.
- `src/generator.rs` - generate ISA specification from classified operands.
- `src/mapping.rs` - build the bidsl mappings from classified encodings.
- `src/prose.pest` - grammar for the MRA prose that is read as data.
- `src/prose.rs` - parser for the MRA prose that is read as data.
- `src/registers.rs` - the register operands the specification declares.
- `src/support.rs` - taxonomy of the MRA source shapes classification
  does not support.
- `src/triage.rs` - triage of every encoding in scope.
- `tests/asmtemplate.rs` - checks the parser against the real MRA data.
- `mappings/` - hand-written mappings the generator includes in its own.
- `tools/` - reference points for the IR's design: how other toolchains
  represent a decoded instruction.

## Rules

- **Defensive checks surface MRA drift.**
  A heuristic checks what it assumes against the corpus and fails
  loudly on a release that breaks it, rather than falling back.
- **Validate at the most general level possible.**
  A check any target could use goes in `isaspec`, `bidsl` or `asmgen`;
  one specific to the MRA is made here, under the rule above.
- **Quote the sentences a prose rule parses.**
  Each rule in `prose.pest` quotes a sentence it matches, verbatim, and
  names its encoding. A rule with alternatives quotes one for each.
