# biasm

Verified bidirectional AArch64 assembler/disassembler, derived from
Arm's Machine Readable Architecture (MRA).

## Layout

- `aarchmrs/` - raw typed access to AARCHMRS JSON. Mechanical;
    classification belongs in specgen.
- `bidsl/` - (bin + lib) compiler for a bidirectional DSL that
    describes encode/decode mappings. Pipeline: parse -> linearize
    -> generate; output targets Verus.
- `build/` - shell-driven build pipeline.
- `isaspec/` - Rust serde types defining the target-agnostic
    intermediate format (`Module`, `Entry`, `Encoding`, `Segment`,
    `IrType`, ...). The canonical definition of the format.
- `mra/` - raw typed access to the ISA XML. `schema.rs` is
    generated; `xml.rs` loads files; `spec.rs` is a higher-level
    spec view. No heuristics.
- `mrsschema/` - (bin + lib) generates Rust types from JSON Schema
    (AARCHMRS dialect of draft-04). Build-time only; regenerates
    `aarchmrs/src/instructions.rs`. Also handles the rustdoc
    pipeline for schema prose.
- `specgen/` - (lib; binary planned) consumes `aarchmrs` and `mra`,
    applies classification and extraction logic, produces `isaspec`
    entries. Three-tier extraction (structural, prose refinement,
    pseudocode); current target is the structural tier on
    `ADD_64_addsub_shift`.
- `xmlschema/` - (bin + lib) infers a Rust schema from sample XML
    and emits Rust source. Build-time only; regenerates
    `mra/src/schema.rs`.
