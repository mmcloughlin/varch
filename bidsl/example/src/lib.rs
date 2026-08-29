//! Example usage of the bidsl language.

#![no_std]
// Lint relaxations for bidsl generated code, covering the whole crate.
#![expect(
    clippy::match_single_binding,
    clippy::needless_pass_by_value,
    unreachable_patterns,
    reason = "generated code rather than hand-written"
)]

mod mappings;

pub use mappings::*;
