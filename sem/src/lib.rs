//! The definitions an encoding's derived semantics are built from.
#![no_std]
#![forbid(unsafe_code)]
#![expect(
    missing_debug_implementations,
    reason = "the crate defines ghost types only"
)]

pub mod bits;
pub mod machine;
pub mod outcome;
