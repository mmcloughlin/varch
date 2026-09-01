//! A verified compiler from a small subset of BPF to AArch64.
//!
//! Small in scope and exact within it: what is covered means what RFC 9669
//! says it means, and what is not covered is absent rather than approximated.
#![no_std]
#![forbid(unsafe_code)]
#![expect(
    missing_debug_implementations,
    reason = "spec-only crate defines ghost types that cannot implement Debug"
)]

pub mod execution;
pub mod machine;
pub mod semantics;
