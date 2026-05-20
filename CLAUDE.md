# biasm

Verified bidirectional AArch64 assembler/disassembler, derived from
Arm's Machine Readable Architecture (MRA).

## Layout

- `aarchmrs/` - typed access to AARCHMRS JSON. Mechanical;
    classification belongs in specgen.
- `bidsl/` - compiler for a bidirectional DSL that describes
    encode/decode mappings. Pipeline: parse -> linearize ->
    generate; output targets Verus.
- `build/` - shell-driven build pipeline.
- `isaspec/` - Rust serde types defining the target-agnostic
    intermediate format. The canonical definition of the format.
- `mra/` - typed access to the Arm MRA XML.
- `mrsschema/` - generates Rust types and documentation from the
    aarchmrs schema.
- `specgen/` - consumes aarchmrs and mra, applies classification
    and extraction logic, produces isaspec entries.
- `xmlschema/` - infers Rust schema types for the mra crate from
    sample XML.
