# sem

The definitions an encoding's derived semantics are built from.

## Layout

- `src/bits.rs` - arbitrary-width bitvectors, corresponding to ASL's `bits(N)`.

## Rules

- **An operation is arithmetic over the whole value, or a cast to a native
  operation.**
  Never a recursion over the width, which cannot be evaluated at 64 bits and
  so cannot be checked at one.
- **Definitions are `open`, against the usual preference for `closed`.**
  A consumer evaluates the body. A carrier's field is public for the same
  reason.
- **Every operation returning a `Bits<N>` carries a well-formedness lemma.**
  A specification function takes no precondition, so fitting the width is
  proved rather than assumed.
- **Every module carries tests at concrete values, and may carry properties.**
  Only a concrete value catches a definition that is quietly vacuous. Where
  cost depends on the width, test at the architecture's own.
