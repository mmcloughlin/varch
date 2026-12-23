---
paths:
  - "arch/aarch64/**"
  - "semc/**"
  - "xmlschema/**"
---

# MRA

Arm's Machine Readable Architecture, describing the A-profile
instruction set, system registers, and features.

## Resources

All four are produced by the build.

- **The ISA XML, at `VARCH_ISA_DATA_PATH`.**
  A file per instruction group: register diagram, assembly template, operand
  explanations, ASL pseudocode. Decoding tree in `encodingindex.xml`.
  Pseudocode library functions in `shared_pseudocode.xml`.
- **The AARCHMRS JSON, at `VARCH_AARCHMRS_DATA_PATH`.**
  Instructions, registers and features as JSON, including the assembly
  grammar the XML lacks. Schema under `schema/`, rendered under `docs/`.
- **The features JSON, at `VARCH_FEATURES_DATA_PATH`.**
  The same features with the titles and descriptions the open-source
  package omits. Required by the ASL bundler.
- **The system register XML, at `VARCH_SYSREG_DATA_PATH`.**
  The system registers and system instructions.

## Rules

- **Answer a question about the architecture from this data.**
  The MRA is the authoritative definition.
- **Read the XML, not the `xhtml/` rendering beside it.**
  The XML contains structured data and attributes not rendered as HTML.
- **Name things the way the DTD does.**
  Most XML tags and attributes are explained in a comment in the DTD
  beside the XML, such as `iform-p.dtd`. Check the XML itself for what a
  value holds, since the DTD's examples are older than the data.
