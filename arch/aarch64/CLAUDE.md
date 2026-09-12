# aarch64

The AArch64 target, derived from Arm's Machine Readable Architecture
(MRA).

## Layout

- `aarchmrs/` - typed access to AARCHMRS JSON. Mechanical;
  classification belongs in specgen.
- `aslgen/` - generates the per-instruction ASL from the MRA, as a
  function of an encoding's fields.
- `mra/` - typed access to the Arm MRA XML.
- `mrsschema/` - generates Rust types and documentation from the
  aarchmrs schema.
- `specgen/` - consumes MRA data, applies classification and
  extraction logic, produces isaspec entries.
- `spec/` - the generated ISA specification, with the mappings it is
  assembled with and the manifest of encodings with derived semantics.
- `sysreg/` - typed access to the Arm system register XML.
