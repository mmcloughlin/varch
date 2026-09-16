# bpf

The BPF target, derived from the IANA registry and RFC 9669.

## Layout

- `iana/` - typed access to the IANA BPF Instructions registry XML.
- `rfc/` - typed access to RFC 9669, the BPF instruction set
  specification.
- `specgen/` - derives the instruction table from the registry and
  the RFC.
