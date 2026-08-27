# sem

The definitions an encoding's derived semantics are built from.

## Layout

- `src/bits.rs` - arbitrary-width bitvectors, corresponding to ASL's `bits(N)`.
- `src/integer.rs` - operations on ASL's unbounded integer.
- `src/machine.rs` - the state an instruction acts on, and the accessors that
  reach it.
- `src/execution.rs` - the result of executing an instruction.
- `src/prelude.rs` - the standard vocabulary for derived specifications.
