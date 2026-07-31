# semc

Derives the semantics of an AArch64 encoding from Arm's pseudocode,
for consumers that need an instruction's meaning stated formally.

## Layout

- `src/ir.rs` - the residual intermediate representation.
- `src/value.rs` - what specialization knows about a value.
- `src/print.rs` - printing a residual as ASL.
- `tests/print.rs` - conformance of the printed form to ASL, checked by
  the reference implementation.

## Rules

- **The residual's shape is the type, not a checked convention.**
  A shape that cannot be built needs no validator. A loop is not
  expressible, a width is an integer rather than an expression, and
  every expression carries a type rather than an optional one. So a
  width that did not fold is a specialization failure, named and
  stopped at, rather than something to represent.
- **Nothing invents a type annotation.**
  The reference implementation is the only typechecker in the system, so
  a residual type is one the reference inferred, converted, or a
  provably sound weakening of it.
- **Names are the reference's, spelled the Rust way.**
  A node, an operator and a type constraint are each called what the
  reference calls them, so reading one tree against the other needs no
  translation table. Where a name is opaque, a doc comment says what it
  means.
- **The printed form is ASL the reference can read.**
  Not merely ASL-shaped. A residual is read against Arm's own text by a
  person, and `aslref` reading it back is a check nothing else in the
  pipeline gives. Where the residual needs a form ASL cannot spell, the
  printer carries it and the deviation is named.
