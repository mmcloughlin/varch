# jitdemo

A demonstration of a verified compiler from a small subset of BPF to AArch64.

## Layout

- `src/machine.rs` - BPF virtual machine state model.
- `src/semantics.rs` - BPF instruction semantics.
- `src/execution.rs` - result of instruction execution.
- `src/layout.rs` - the layout of a BPF program's compiled code.
- `src/lower.rs` - lowering a BPF instruction to AArch64.
- `src/aarch64.rs` - execution of the AArch64 instructions the lowering emits.
- `src/compile.rs` - compiling a BPF program to AArch64 machine code.
- `src/theorem.rs` - what the per-instruction simulation theorem states.
- `src/simulation.rs` - the theorem and its proof.
- `tests/compile.rs` - test cases for compiling a program.
- `conformance/` - runs the conformance programs the compiler compiles.

## Rules

- **Small in scope, exact within it.**
  Limited to a subset of instructions, faithful to RFC 9669 within it.
- **An encoding is named as the standard names it.**
  `{ADD, X, ALU64}` is `ADD_X_ALU64(state, src_reg, dst_reg)` for the
  semantics function. Fields in encoding order.
