//! AArch64 instruction semantics, derived from Arm's pseudocode.
#![no_std]
#![forbid(unsafe_code)]
#![expect(
    missing_debug_implementations,
    reason = "spec-only crate defines ghost types that cannot implement Debug"
)]

pub mod execution;
mod generated;
pub mod machine;
pub mod memory;
pub mod prelude;
pub mod properties;
pub mod semantics;
pub mod step;
#[cfg(verus_keep_ghost)]
mod spec_tests {
    mod encodings;
}

pub use generated::{declarations, encodings};
