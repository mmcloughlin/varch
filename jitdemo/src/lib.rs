//! A verified demo compiler from a small subset of BPF to AArch64.
#![no_std]
#![forbid(unsafe_code)]
#![expect(
    missing_debug_implementations,
    reason = "spec-only crate defines ghost types that cannot implement Debug"
)]

pub mod execution;
pub mod machine;
pub mod semantics;
