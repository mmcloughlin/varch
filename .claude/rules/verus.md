---
paths:
  - "asm/**/*.rs"
  - "bidir/**/*.rs"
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
- **Encode value bounds as `#[verifier::type_invariant]`.**
  Make invalid states unrepresentable (`v <= MAX`) so no construction can
  violate them.
- **Recover the invariant in exec with `use_type_invariant`.**
  An exec method that relies on it calls `use_type_invariant(self)` in a
  `proof` block.
- **Public APIs carry no `requires`.**
  A `pub` `requires` binds only verified callers, so it is unsound from
  unverified safe Rust; keep it `pub(crate)` behind a checked or total
  public entry point (Verus's experimental `-V check-api-safety` checks this).
