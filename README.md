# varch

Verified ISA encodings and semantics for [Verus](https://github.com/verus-lang/verus).

`varch` is a library for verified machine-code programming in Rust. It provides
a safe Rust API for ISA instructions, encoding and decoding of their machine
code, and semantics in Verus to reason about instruction behavior. `varch` is
substantially code-generated from official ISA specifications, such as Arm's
[machine-readable architecture
data](https://developer.arm.com/Architectures/A-Profile%20Architecture#Downloads).

- **Safe instruction API.**
  Invalid operands cannot be constructed.
- **Verified encoding and decoding.**
  Encoders and decoders are verified in Verus to round-trip (on canonical
  forms).
- **Instruction semantics.**
  AArch64 instruction semantics as Verus specifications, derived from Arm's ASL
  pseudocode.

## Status

In development.
Covers the general-purpose instructions of the AArch64 base architecture.

## License

`varch` is available under the [MIT License](LICENSE).
This project relies on code generation from external data sources:
see [third-party notices](NOTICE.md) for their license terms.
