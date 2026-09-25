# BPF instruction notation

RFC 9669's pseudocode notation for instruction descriptions.

The RFC describes an instruction's operation in a small C-like notation, such
as `dst += imm` or `if dst == imm goto +offset`. The IANA registry uses it
for most instruction descriptions, which the RFC's Appendix A first
published.

## Layout

- `src/notation.pest` - pest grammar for the pseudocode.
- `src/parse.rs` - parse a statement into the syntax tree.
- `src/print.rs` - print the syntax tree as pseudocode.
