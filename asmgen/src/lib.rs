//! Generate a bidirectional assembler/disassembler from isaspec data.

pub mod generate;
pub mod synthesize;

pub use crate::generate::generate;
pub use crate::synthesize::synthesize_types;
