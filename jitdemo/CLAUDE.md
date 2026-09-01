# jitdemo

A demonstration of a verified compiler from a small subset of BPF to AArch64.

## Layout

- `src/machine.rs` - BPF virtual machine state model.
- `src/semantics.rs` - BPF instruction semantics.
- `src/execution.rs` - result of instruction execution.

## Rules

- **Small in scope, exact within it.**
  Limited to a subset of instructions, faithful to RFC 9669 within it.
- **An encoding is named as the standard names it.**
  `{ADD, X, ALU64}` is `ADD_X_ALU64(state, src_reg, dst_reg)`.
  Fields in encoding order.
