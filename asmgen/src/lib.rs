//! Generate a bidirectional assembler/disassembler from isaspec data.

pub mod emit;
pub mod synthesize;

pub use crate::emit::emit_crate;
