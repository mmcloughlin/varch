# biasm

Verified bidirectional AArch64 assembler/disassembler, derived from
Arm's Machine Readable Architecture (MRA).

## Layout

- `aarchmrs/` - typed access to AARCHMRS JSON. Mechanical;
  classification belongs in specgen.
- `asmgen/` - generates the verified assembler/disassembler
  from isaspec data and bidsl mappings.
- `bidsl/` - compiler for a bidirectional DSL that describes
  encode/decode mappings. Generates verified Rust code targeting
  Verus.
- `build/` - shell-driven build pipeline.
- `isaspec/` - Rust serde types defining the target-agnostic
  intermediate format. The canonical definition of the format.
- `mra/` - typed access to the Arm MRA XML.
- `mrsschema/` - generates Rust types and documentation from the
  aarchmrs schema.
- `specgen/` - consumes MRA data, applies classification and
  extraction logic, produces isaspec entries.
- `specs/` - generated ISA specifications.
- `xmlschema/` - infers Rust schema types for the mra crate from
  sample XML.
