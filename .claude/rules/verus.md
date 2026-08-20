---
paths:
  - "asm/**/*.rs"
  - "bidir/**/*.rs"
  - "sem/**/*.rs"
---

# Verus

- **A proof's summary states the property it establishes.**
  In plain words, as the thing a reader gains: "encoding a value then
  decoding the result returns the original, wherever encoding
  succeeds". The `requires` and `ensures` are there to be read, so
  restating them adds nothing.
- **Use `x@`, not `x.view()`.**
  The `@` operator is the view in specs.
- **`closed` spec by default; `open` only when callers must unfold it.**
  A closed body keeps proofs from depending on internals; open it only
  where a consumer, such as a generated codec spec, needs the definition.
- **`returns <expr>` when the postcondition is just `result == <expr>`.**
  It reads as the function's value; reserve `ensures` for anything more.
- **Name the return only when a clause references it.**
  Use `-> T`; drop an unreferenced `-> (r: T)` binding.
- **Encode an exec type's value bounds as `#[verifier::type_invariant]`.**
  Make invalid states unrepresentable (`v <= MAX`) so no construction can
  violate them. A ghost type states its bound as a `wf()` predicate instead,
  proved preserved by each operation.
- **Recover the invariant in exec with `use_type_invariant`.**
  An exec method that relies on it calls `use_type_invariant(self)` in a
  `proof` block.
- **Public exec APIs carry no `requires`.**
  A `pub` `requires` binds only verified callers, so it is unsound from
  unverified safe Rust; keep it `pub(crate)` behind a checked or total
  public entry point (Verus's experimental `-V check-api-safety` checks this).
  A `pub proof fn` is exempt.
- **Import a specification item under `#[cfg(verus_keep_ghost)]`.**
  Naming one in a `use` fails to resolve in a build without Verus, as vstd's
  own imports show; prefer this to a glob with an `unused_imports` allow.
- **Test a specification with a `proof fn test_*`.**
  Private and beside what it checks, asserting in the body over a concrete
  value or a quantifier. Not a `#[cfg(test)]` module, which verify misses.
- **A spec-only type is declared `ghost struct`.**
  Any use of it in compiled code is then rejected, so "this never runs" is
  checked rather than intended.
