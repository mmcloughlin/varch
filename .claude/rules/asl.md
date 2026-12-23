---
paths:
  - "asl/**"
  - "aslstd/**"
  - "arch/aarch64/aslgen/**"
  - "semc/**"
---

# ASL

## Resources

All three are produced by the build.

- **The ASL Reference, at `VARCH_ASL_REFERENCE_PATH`.**
  Arm's authoritative definition of the language. Extract with `pdftotext`
  and grep; it runs to 1000+ pages.
- **The ASL Readers' Guide, at `VARCH_ASL_READERS_GUIDE_PATH`.**
  Arm's informal guide to the pseudocode.
- **`aslref`, at `VARCH_ASLREF_PATH`.**
  The reference implementation, built from pinned herdtools7 sources.

## Rules

- **Determine ASL language behavior from the documents and `aslref` together.**
  The ASL Reference defines the language, and the reference implementation
  is the cheapest way to confirm it by experiment. A disagreement between
  them is unexpected, not something to work around.
