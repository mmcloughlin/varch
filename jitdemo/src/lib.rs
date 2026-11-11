//! A verified demo compiler from a small subset of BPF to AArch64.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod aarch64;
pub mod compile;
pub mod execution;
pub mod layout;
pub mod lower;
pub mod machine;
pub mod semantics;
pub mod simulation;
pub mod theorem;
