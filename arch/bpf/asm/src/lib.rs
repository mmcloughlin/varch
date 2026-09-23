//! BPF assembler/disassembler.
#![no_std]
#![forbid(unsafe_code)]

mod generated;

pub use generated::{encodings, operands, types};

asmgen_macros::assembler!();
