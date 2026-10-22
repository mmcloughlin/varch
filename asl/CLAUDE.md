# ASL

Arm's Architecture Specification Language (ASL) library.

## Layout

- `aslexport/` - OCaml tool exporting the reference's typed AST as JSON.
- `profile/` - configuration of Arm's pseudocode that defines the target
  machine. The reference and the export both read `sources/` and
  `patches/`, and only the export patches in `overrides/`.
- `src/ast.rs` - the AST.
- `src/reader.rs` - reads an exported program into the AST.
- `src/program.rs` - an exported program's declarations, indexed by name.
- `src/profile.rs` - the profile's files and the machine they make, and the
  target state table and the ASL printed from it.
- `src/differential.rs` - compares two ASL calls under the reference.
- `src/differential/state.rs` - machine state as a single snapshot of
  bytes, and the ASL that serializes and deserializes it.
- `src/differential/stream.rs` - the event stream the harness publishes,
  read back into verdicts.
- `src/differential/prelude.asl` - supporting definitions for running
  differential tests in ASL.
- `src/differential/patch.asl` - stubs for subprograms outside the target
  profile, throwing exceptions the harness can catch.
- `tests/conformance.rs` - checks the AST against the whole
  architecture's exported tree.
- `tests/differential.rs` - a self-test of the harness, on trivial ASL
  with a known answer.
- `tests/alternatives.rs` - checks the profile's alternatives against Arm's
  definitions.
- `tests/common/` - shared helpers for accessing test dependencies.

## Rules

- **The reference implementation defines correct behavior.**
  herdtools7 asllib is authoritative for what parses and what the tree
  means. Resolve questions by testing `aslref`, not by judgement.
- **The AST is the reference's own tree, desugared and type checked.**
  Not the surface syntax.
- **Names are the reference's, spelled the Rust way.**
  A node is named for its counterpart in the reference AST, adapted to Rust
  conventions.
- **Conformance is tested against the whole architecture.**
  Not against samples. Every declaration must read, and re-serializing it must
  reproduce the bytes it came from, so that the tree demonstrably conforms to
  the reference.
- **Stay in sync.**
  Upstream changes should be caught with loud checks.
  Stay in sync with code-generation and automated tests.
  Use exhaustive matches, compiler warnings, and defensive assertions.
- **Read by streaming.**
  The export is multiple gigabytes as an AST. A consumer that analyses a
  program indexes the declarations it looks up by name and lets the rest
  go past.
- **The profile defines the target machine.**
  The reference implementation and the export read the same definition, so the
  two agree on the machine. Overrides are only applied to the export alone, so
  they are checked against the reference.
