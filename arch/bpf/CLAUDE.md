# bpf

The BPF target, derived from the IANA registry and RFC 9669.

## Layout

- `asm/` - the assembler/disassembler generated from the specification.
- `conformance/` - typed access to the BPF conformance suite's tests.
- `iana/` - typed access to the IANA BPF Instructions registry XML.
- `notation/` - RFC 9669's pseudocode notation, parsed and printed.
- `rfc/` - typed access to RFC 9669, the BPF instruction set
  specification.
- `spec/` - the generated ISA specification.
- `specgen/` - derives the ISA specification from the standards.
