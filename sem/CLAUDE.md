# sem

The definitions an encoding's derived semantics are built from.

## Layout

- `src/bits.rs` - arbitrary-width bitvectors, corresponding to ASL's `bits(N)`.
- `src/machine.rs` - the state an instruction acts on, and the accessors that
  reach it.
- `src/execution.rs` - the result of executing an instruction.
