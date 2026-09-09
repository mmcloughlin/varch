//! Example usage of the bidsl language.

#![no_std]
// Lint relaxations for bidsl generated code, covering the whole crate.
#![expect(
    clippy::match_single_binding,
    unreachable_patterns,
    reason = "generated code rather than hand-written"
)]

pub mod mappings;
