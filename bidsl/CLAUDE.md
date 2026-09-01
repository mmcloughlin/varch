# bidsl

A compiler for a bidirectional DSL that describes encode/decode mappings between IR
representations and binary encodings of AArch64 instructions. The compiler generates verified
Rust code targeting Verus.

## Layout

- `builtins/` - the `bidsl-builtins` runtime, vendored into generated crates.
- `example/` - the `bidsl-example` crate: .bi examples with their generated Rust
  and intermediate representations beside them
- `src/bi.rs` - bidirectional mapping AST.
- `src/bidsl.pest` - PEG grammar for the bidirectional DSL.
- `src/derive.rs` - derivations over one clause: the calls a direction runs.
- `src/diag.rs` - compiler diagnostics: located errors, and how they report.
- `src/generate.rs` - the generated crate: which modules it holds, where each
  is written, and what it brings into scope. `generate/rust.rs` is the
  rendering itself, from the `uni` AST to Verus Rust.
- `src/parse.rs` - pest-driven parser producing `bi::File`.
- `src/print.rs` - `Printer`, the formatted output every rendering
  writes through, and one module per rendering: `print/bi.rs` for
  bidsl source and `print/uni.rs` for the unidirectional dump. A type
  renders itself, through `Display` in `src/types.rs`.
- `src/program.rs` - the files a program is built from, by module name.
- `src/project.rs` - lowers `bi::File` to `uni::Program`.
- `src/refs.rs` - the modules a module refers to, for its `use` lines.
- `src/source.rs` - source files and positions, and the nodes that carry them.
- `src/types.rs` - shared type representations used by `bi` and `uni`.
- `src/uni.rs` - unidirectional function AST.
- `tests/parse.rs` - integration tests over the parser and AST round-trip.

## Build, Test, and Verify

```bash
# Lint (must pass clean)
cargo clippy --tests

# Run all tests
cargo test

# Read one module at another stage
cargo run -- dump <file>.bi --output <file>.uni

# Generate Verus code, as a crate
cargo run -- generate --out-dir <dir> --module-list <dir>.rs <file>.bi...

# Format generated Verus code
verusfmt <dir>/*.rs
cargo fmt -p <crate>

# Verify
cargo verus focus -p <crate> -- --no-cheating
```

The main build pipeline automates this cycle: it regenerates and formats
every committed `example/*` output and enforces drift detection on them. The
examples verify with the rest of the workspace, since the crate is a member of
it.

## Pipeline

```text
.bi sources -> parse -> program::Program (a bi::File per module)
                             |
                             +- project -> uni::Program -> print (.uni)
                             |
                             +- generate -> .rs (Verus)
                             |
                             +- print (.bi), json (.json)
```

- **program::Program**: The files a program is built from, and an index of every
  name they declare. A `FileId` is a file's position in insertion order; the
  builtins prelude is module zero.
- **bi::File**: Bidirectional AST for a single source file.
- **References**: Emission looks up the names a module reaches and writes a
  `use` line per module declaring one, so imports are never written by hand.
- **uni::Program**: Unidirectional AST (forward/backward function pairs).
- **Projection**: Each `mapping` becomes two functions, one per direction. A direction reads
  one end and builds the other, so each clause becomes a match arm: the read end as the
  pattern, the calls the clause runs, and the built end as the value.
- **Derivations**: The calls one clause runs in one direction, and the order they run in.
  Read end first, since the built end depends on them.
- **Code generation**: Produces spec functions, exec functions, round-trip proof lemma stubs,
  and a well-formedness impl for each declared type.
- **Crate**: A generated crate (`generate::Crate`): a program plus where each
  module is written. Adding a module places it, so `Crate::write` renders every
  module it places and emits `builtins.rs` once when any reaches the builtins.

## Design Patterns

### AST

- **`Pos`**: a node is written at a `Loc` - a `FileId` with a `LineCol` - `Synthetic` because a
  generator produced it, or `Unknown`. A tree deserialized from `.bi.json` is all `Unknown`,
  since the serialized form drops positions.
- **`Positioned<T>` and `Ident`** carry a position that equality and serialization ignore, so
  the `.bi.json` fixtures pin AST shape rather than formatting.
- **`Kind` suffix convention**: Enum AST types use `ExprKind`, `ValueKind`, `DeclKind` etc.
  Type aliases `type Expr = Positioned<ExprKind>` provide the clean names.
- **JSON serialization**: using `serde`
- **Shared types**: `types.rs` and `source.rs` are shared between `bi` and `uni` modules via
  `pub use` re-exports.

### Parsing

- **Pest**: uses Pest parser-generator with a PEG grammar in `src/bidsl.pest`. Key rule
  modifiers: `@{}` atomic, `_{}` silent.

### Renderings

- **One format, one writer.** `print/bi.rs` writes bidsl source, `print/uni.rs`
  the unidirectional dump, `generate/rust.rs` the Verus Rust. A node category
  is not a format, so a rendering stays in one file however long it grows.
- **Outside-in.** A writer reads in the order its output descends, from the
  whole file down to the leaves, with a `// Section.` comment where a group of
  methods covers one stage.
- **Free functions for what needs no output.** A fragment computed rather than
  written - how a bidsl type is spelled in Rust, say - sits below the writer as
  a plain function.
- **The printer indents.** `Printer` opens a line at the depth in force when
  its first character arrives, so a writer calls `indent` and `dedent` and
  never writes the whitespace itself.

## Tests

Parsing:

- Integration test `tests/parse.rs`
- Test cases in `tests/cases/*.bi` and `*.bi.json`
- Tests parsing to expected AST and print/parse roundtrip

## CLI

```bash
cargo run -- dump <path> --output <path>
cargo run -- generate --out-dir <dir> --module-list <path> <path>...
```

Inputs are positional and outputs are named. `dump` writes one module at
another stage, inferred from the output extension:
`.bi` (DSL source), `.json` (AST) or `.uni` (unidirectional functions).
`generate` writes a set of modules as a Rust crate, which is what Verus code
needs, since a module names its siblings and the vendored runtime.
