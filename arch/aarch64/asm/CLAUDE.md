# aarch64-asm

Bidirectional assembler/disassembler for AArch64.

## Layout

- `src/imm.rs` - handwritten logical-immediate decode/encode
  algorithm.
- `src/regs.rs` - handwritten register operands.
- `src/generated.rs` - asmgen-emitted module list; do not edit by
  hand.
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
