//! AArch64 assembler/disassembler.
#![no_std]
#![forbid(unsafe_code)]

mod generated;
pub mod imm;
mod regs;
#[cfg(verus_keep_ghost)]
mod spec_tests;

pub use generated::{encodings, operands, types};

asmgen_macros::assembler!();
asmgen_macros::printer!();

// Keep both forms of an instruction to a reasonable size.
const _: () = assert!(size_of::<Inst>() <= 16, "Inst must fit 16 bytes");
const _: () = assert!(size_of::<Fields>() <= 16, "Fields must fit 16 bytes");
