---
paths:
  - "asm/**/*.rs"
  - "bidir/**/*.rs"
  - "bidsl/builtins/**/*.rs"
  - "jitdemo/**/*.rs"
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
  A closed body keeps proofs from depending on internals.
- **Keep an open body small.**
  Verus exports it to every module that can reach it, so a short
  predicate is free and a large match bloats the whole crate. Export a
  lemma for the caller instead.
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
- **Test specifications with a `proof fn test_*`.**
  Check properties with `assert` in the body.
  Take variables as parameters instead of quantifying over them.
- **Spec tests in a `spec_tests` module in the file they check.**
  The spec equivalent of a unit test module, private and beside the code.
  Not a `#[cfg(test)]` module, which is ignored by Verus.
  Gate the module with `#[cfg(verus_keep_ghost)]`.
  Reach the code with `use super::*`; import what only the tests need.
- **A crate-level `spec_tests` where there is no file to sit beside.**
  Verus does not verify `tests/`, so that tier lives in `src/`.
  One submodule per subject, named for what it checks.
- **A spec-only type is declared `ghost struct`.**
  Any use of it in compiled code is then rejected, so "this never runs" is
  checked rather than intended.
