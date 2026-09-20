# aarch64-asm

Bidirectional assembler/disassembler for AArch64.

## Layout

- `src/lib.rs` - handwritten core: the `Inst` enum and its
  `encode`/`decode`, built on the bidir mapping traits.
- `src/encoding.rs` - macro-generated mappings over the whole
  instruction set, and the composite of the two layers.
- `src/packing.rs` - macro-generated bit-packing between encoding
  fields and the word.
- `src/decode.rs` - macro-generated decode tree and routing
  lemmas.
- `src/properties.rs` - static assertions that each mapping
  implements every bidir property.
- `src/recommended.rs` - macro-generated predicates for the field
  values the register diagram recommends.
- `src/imm.rs` - handwritten logical-immediate decode/encode
  algorithm.
- `src/regs.rs` - handwritten register operands.
- `src/generated.rs` - declares the asmgen-emitted submodules
  and carries the lint relaxations they need.
- `src/generated/` - asmgen-emitted source tree; do not edit by
  hand.
- `src/spec_tests.rs` - specification tests of the assembler's
  behavior.
- `tests/encode_decode.rs` - test cases for encode and decode.
- `tests/diff.rs` - differential tests against external
  assemblers via the extasm crate. Feature-gated.

## Rules

- **The crate stays panic-free.** Both `encode` and `decode`
  return `Option`; no `expect`/`unwrap` on the call path.
- **No `unsafe`.** Enforced by `#![forbid(unsafe_code)]`.
- **Minimize hand-edits.** Always prefer code generation from
  the isaspec format over editing files in this crate by hand.
