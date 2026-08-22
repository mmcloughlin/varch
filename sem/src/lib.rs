//! The definitions an encoding's derived semantics are built from.
#![no_std]
#![forbid(unsafe_code)]
#![expect(
    missing_debug_implementations,
    reason = "spec-only crate defines ghost types that cannot implement Debug"
)]

pub mod bits;
pub mod execution;
pub mod machine;
