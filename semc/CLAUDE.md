# semc

Derives the semantics of AArch64 encodings from Arm's ASL pseudocode.

Arm's MRA provides per-instruction pseudocode as a function of its encoding
fields. Deriving semantics for a single encoding requires specialization, or
partial evaluation, of that pseudocode against the values the encoding
fixes, leaving its operand fields free. The residual after specialization
and further simplification passes is the encoding's semantics, as a function
of those remaining fields. In this way we automatically derive concise
semantic programs from MRA pseudocode, which can be emitted as Verus
specifications to support verified machine-code generation.

## Layout

- `src/bind.rs` - the function call an encoding's semantics is.
- `src/boundary.rs` - where translation stops, as a table.
- `src/ir.rs` - semantics intermediate representation.
- `src/value.rs` - value domain used in ASL specialization.
- `src/typing.rs` - the type domain of the semantics.
- `src/eval.rs` - evaluating an operation against the value domain.
- `src/specialize.rs` - specializing an encoding's pseudocode.
- `src/specialize/` - the pieces specialization is written against.
- `src/specialize/builder.rs` - the semantics under construction.
- `src/specialize/locals.rs` - the scopes of the pseudocode being read.
- `src/analysis.rs` - deriving facts from a whole semantics program.
- `src/architecture.rs` - specializing every encoding, and what comes of each.
- `src/validate.rs` - validating that semantics are well formed.
- `src/differential.rs` - differential testing of semantics against their
  pseudocode.
- `src/print.rs` - print semantics as ASL programs.
- `src/verus.rs` - syntax tree for generating Verus source.
- `src/verus/` - the pieces the syntax tree is written against.
- `src/verus/print.rs` - print the syntax tree as Verus.
- `src/support.rs` - taxonomy of what specialization does not support.
- `tests/bind.rs` - checks binding against the real MRA data.
- `tests/boundary.rs` - checks the boundary table against the real export.
- `tests/eval.rs` - checks the evaluation rules against the reference.
- `tests/specialize.rs` - specializes the whole architecture, and checks
  the semantics it builds.
- `tests/differential.rs` - checks every encoding that specializes against
  its pseudocode under the reference.
- `tests/print.rs` - checks semantics IR serialization and printing
  against the reference.
- `tests/verus.rs` - checks the syntax tree's printed form against the
  Verus compiler.
- `tests/data/` - test data, under a directory per test that owns it.
- `tests/data/specialize/` - expected semantics for named encodings.
- `tests/data/verus/` - stand-ins for the library the printed trees call.
- `tests/data/verus/expected/` - expected Verus for named syntax trees.
- `tests/common/` - shared helpers for accessing test dependencies.

## Rules

- **The printed form is ASL checked against the reference.**
  Semantics print as valid ASL. Tests check that `aslref` parses the
  printed output.
- **The emitted form is Verus both tools accept.**
  A golden is the printed tree laid out by `verusfmt`, which is the form
  that would be committed, and a test checks that `verus` compiles it
  against stand-ins for the library the specifications call. The two
  parse with grammars of their own, so accepting one says nothing about
  the other.
- **The formatter decides layout; the printer decides grouping.**
  A body is printed as one line of spaced tokens, since `verusfmt` lays
  out whatever it is given. Redundant parentheses it leaves alone, so
  those are the printer's own to decide.
- **A function's signature comes from the generator that wrote it.**
  Binding takes the name and parameters of an instruction's function from
  `aslgen`, so the caller and the declaration cannot drift apart.
- **Translation stops only where the boundary table says.**
  `src/boundary.rs` names the calls the semantics keep; every other
  call is translated by traversing the callee.
- **The value domain manipulates bits; evaluation applies ASL's rules.**
  `src/value.rs` holds the capability: slicing, shifting, extension,
  equality on part-known values. `src/eval.rs` holds the policy over it,
  such as which primitives evaluate and what the architecture asserts.
- **Typing comes from the reference implementation whenever possible.**
  It type checked the pseudocode already. The `typing` module only fills
  the gaps left in the exported ASL.
