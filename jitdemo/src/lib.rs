//! A verified demo compiler from a small subset of BPF to AArch64.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod compile;
pub mod execution;
pub mod inst;
pub mod lower;
pub mod machine;
pub mod semantics;
pub mod simulation;
