# biasm

Verified bidirectional assemblers and disassemblers with instruction
semantics, for high-assurance code generation.

## Layout

- `arch/` - one directory per target architecture.
- `asl/` - bridge from Arm's ASL reference implementation into
  Rust.
- `aslstd/` - ASL's standard library for instruction semantics written in
  Verus.
- `asmgen/` - generates verified assemblers/disassemblers from
  isaspec data and bidsl mappings.
- `bidir/` - traits for verified bidirectional mapping properties.
- `bidsl/` - compiler for a bidirectional DSL that describes
  encode/decode mappings. Generates verified Rust code targeting
  Verus.
- `build/` - shell-driven build pipeline.
- `extasm/` - interface to third-party assembler and disassembler
  implementations.
- `isaspec/` - Rust serde types defining the target-agnostic
  intermediate format. The canonical definition of the format.
- `jitdemo/` - a verified demo compiler from a BPF subset to AArch64.
- `prim/` - primitive types with verified properties.
- `semc/` - derives the semantics of an encoding from Arm's ASL
  pseudocode.
- `testing/` - crates that support tests.
- `xmlschema/` - infers Rust schema types for the mra, sysreg,
  bpf-iana and bpf-rfc crates from sample XML.
