# aslgen

Generates the per-instruction ASL from Arm's Machine Readable Architecture.

The MRA publishes an instruction's register diagram, decode block and
operation block separately. This assembles them into one ASL function per
instruction class, taking the encoding's fields as parameters, so that a
specification derived from it is a function of the operands rather than of
the instruction word.

## Layout

- `src/func.rs` - the ASL function an instruction class becomes, and its
  signature.
- `src/generator.rs` - the whole program, ordered by function name.
- `src/main.rs` - command line entry point.
- `tests/generate.rs` - generation against the real MRA data.
- `tests/expected/` - expected text for named functions.

## Rules

- **The pseudocode is copied, not rewritten.**
  Only the signature and the section framing are generated. Arm's text
  passes through indented and otherwise untouched.
- **The reference is the check.**
  The generated file type-checks as part of the bundle, which covers
  syntax, names and types. The expected functions cover what it cannot
  see: that a page's pseudocode reaches the class it belongs to.
