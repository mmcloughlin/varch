---
paths:
  - "**/*.rs"
---

# Rust

## Types

- **Make invalid states unrepresentable.**
  Push invariants into the type system. Enums with data variants
  instead of structs whose fields are only meaningful in certain
  combinations. `Option` for absent values, never sentinels.
- **Newtype wrappers carry semantic meaning.**
  `struct Miles(f64)` vs `struct Kilometers(f64)`, `struct UserId(u64)`
  vs a bare `u64`. The compiler catches mixups it would otherwise
  let through.
- **Use the strongest available std type at boundaries.**
  `PathBuf`/`Path` for paths, not `String`/`&str`. Convert at the
  edge; don't push weakly-typed strings through internal code.
- **`bool` parameters become descriptive enums.**
  `print_page(Sides::Both, Output::BlackAndWhite)` reads at the
  call site; `print_page(true, false)` does not.
- **`Option` parameters need a meaning at the call site.**
  Public ones most. `set_read_timeout(None)` says "no timeout"; where
  `None` would only mean the caller had nothing, take the value or
  offer two functions.
- **Avoid bare tuples in data-carrying types.**
  Prefer `struct Field { name: String, width: u8 }` to `(String, u8)`
  for struct fields and public signatures.
- **Prefer named structs over inline struct variants.**
  Lean toward `enum E { V(V) }` with a separate `struct V { ... }`
  rather than `enum E { V { ... } }`, so the variant stays a thin tag
  and the payload is a named, reusable type. Not a hard rule - inline
  fields are fine for a small, local variant.

## Errors

- **Fallible operations return `Result`.**
  Reachable runtime errors propagate; panics are reserved for
  programming bugs and assertion failures. `anyhow::Result` is
  fine for libraries and binaries alike; reach for a concrete
  `thiserror` enum when callers need to match on variants.
- **Prefer `.expect("invariant")` over bare `.unwrap()`.**
  When a panic is genuinely unreachable, `.expect()` records why.
  Tests, and places where the invariant is obvious from immediate
  context (an infallible `write!` to `String`, a pest pair whose
  grammar shape is fixed), may use `.unwrap()`.

## API design

- **Hide smart pointers behind domain types.**
  `Rc`, `Arc`, `Box`, `RefCell` are implementation details. Public
  signatures expose domain concepts, not the storage strategy.
- **Return values, not out-parameters.**
  Tuples and structs for multiple returns. `&mut` outputs hinder
  composition and obscure intent.
- **Expose intermediate results to avoid duplicate work.**
  If callers will likely want a value computed mid-function,
  return it. Don't force them to recompute.
- **Constructors: `new()` for the canonical form, domain verbs otherwise.**
  `File::open`, `TcpStream::connect`, `Vec::with_capacity`. Use
  `_with_<thing>` for option-bearing variants. Reach for a builder
  once there are four or more meaningful initialization permutations.

## Naming

- **No `get_` prefix on getters.**
  `value()` not `get_value()`. The bare verb reads better at
  the call site.
- **Conversion prefixes signal cost.**
  `as_X` is a cheap borrow-only view; `to_X` does real work
  (allocation, transformation); `into_X` consumes `self`. Pick
  the one whose cost matches the operation.
- **Avoid weasel-word suffixes: `Manager`, `Service`, `Factory`, `Helper`, `Utils`.**
  Find a name that describes the thing. If you can't, the type
  is probably doing too much.
- **Test names are terse fragments, not sentences.**
  Verb and object, no articles: `test_rejects_duplicates` rather
  than `test_a_name_declared_twice_is_rejected`. The shortest
  fragment that says which case it is; the body says the rest.

## Traits

- **Public types implement `Debug`.**
  Required for logs, panic messages, and the debugging experience
  of every downstream caller.
- **Implement `Display` for types meant to be read.**
  Error types, identifiers, anything that ends up in user-facing
  output. `Display` and `Debug` are different audiences.
- **Default to generics; reach for `dyn Trait` only with reason.**
  Monomorphization is faster and gives better diagnostics.
  Trait objects are for heterogeneous collections or measured
  code-size pressure.
- **Seal traits not meant for downstream impls.**
  Add a private `sealed::Sealed` supertrait so adding methods
  later is not a breaking change.

## Unsafe

- **No `unsafe`. Discuss exceptions before writing them.**
  The project has no use for `unsafe` blocks or `unsafe fn`.
  If a concrete need arises - FFI, measured perf, a novel
  abstraction - raise it first and decide together.

## Modules and visibility

- **`use` statements at the module top.**
  Imports live above any items, never inside a function or
  block. Function-scoped imports hide dependencies and complicate
  refactors.
- **Default to private; `pub(crate)` for internal helpers.**
  Smaller public surface is easier to evolve. `pub` only what
  callers genuinely need.
- **Re-export items individually, not via `pub use foo::*`.**
  The public surface stays grep-able and intentional.
- **Re-export third-party types that appear in your public API.**
  Callers shouldn't need a direct dependency on `bytes` just to
  name a type your function returns.
- **Split the crate when in doubt.**
  Smaller crates compile in parallel and document their
  boundaries by existence. Workspace-internal crates are cheap.

## Documentation

- **Public types, traits, and free functions carry rustdoc.**
  One-sentence summary on the first line, under 15 words. Fields,
  variants, and method names that read clearly from context need
  no separate prose.
- **Summary line, blank, then detail.** Elaboration follows in a
  paragraph after a blank line; rustdoc shows the first paragraph as
  the short description, so the summary stands alone.
- **Doc comments describe the API; ordinary comments explain the code.**
  Doc comments (`///`, `//!`) read independent of the implementation;
  put implementation detail and rationale in ordinary comments.
- **Doc examples use `?`, never `.unwrap()`.**
  They are compiled as tests and model how callers should write
  the code. Wrap in `fn main() -> Result<(), Box<dyn Error>>` if
  needed.
