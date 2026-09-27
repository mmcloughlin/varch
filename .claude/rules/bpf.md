---
paths:
  - "arch/bpf/**"
  - "jitdemo/**"
---

# BPF

## Resources

All four are produced by the build.

- **RFC 9669, at `BIASM_BPF_RFC_XML_PATH`.**
  The BPF instruction set specification, as the XML the RFC Editor
  publishes. Parsed by `bpf-rfc`.
- **RFC 9669 in text form, at `BIASM_BPF_RFC_TEXT_PATH`.**
  The same document rendered for reference, with section numbers and
  tables intact.
- **The IANA BPF Instructions registry, at `BIASM_BPF_REGISTRY_PATH`.**
  The assigned instructions and conformance groups, as the XML the
  registry publishes. Parsed by `bpf-iana`.
- **The BPF conformance suite's tests, at `BIASM_BPF_CONFORMANCE_PATH`.**
  The suite's tests as JSON Lines: each program as instruction words,
  its initial memory and the value it must leave in `r0`. Read by
  `bpf-conformance`.

## Rules

- **The text form is for reference; the XML is what we derive from.**
  A question about what RFC 9669 says is a grep in the text, which
  cites by section number.
- **Cite the RFC liberally, quoting from the text form.**
  A quotation with its section lets a reader audit our reading against
  the document. It matters most in a Verus specification, where the
  proof ties the code to the spec and only a reader ties the spec to
  the RFC.

  ```rust
  // RFC 9669 Section 3.1: "the source and destination register
  // numbers, encoded as follows on a little-endian host".
  ```

- **The RFC defines the instruction set; the registry records the
  assignments.**
  Appendix A supplies the registry's initial contents, and instructions
  are registered rather than published thereafter, so a later opcode
  appears in the registry alone.
