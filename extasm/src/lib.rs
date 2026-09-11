//! Third-party assemblers and disassemblers.

use anyhow::{Result, ensure};

#[cfg(feature = "capstone")]
pub mod capstone;

#[cfg(feature = "llvm")]
pub mod llvm;

pub trait Assembler {
    fn assemble_all<I>(&self, asm: I) -> Result<Vec<Vec<u8>>>
    where
        I: IntoIterator,
        I::Item: AsRef<str>;

    fn assemble(&self, asm: &str) -> Result<Vec<u8>> {
        let mut encoded = self.assemble_all([asm])?;
        ensure!(
            encoded.len() == 1,
            "expected 1 encoding, got {}",
            encoded.len()
        );
        Ok(encoded.remove(0))
    }
}

pub trait Disassembler {
    fn disassemble_all<I>(&self, encoded: I) -> Result<Vec<String>>
    where
        I: IntoIterator,
        I::Item: AsRef<[u8]>;

    fn disassemble(&self, encoded: &[u8]) -> Result<String> {
        let mut asms = self.disassemble_all([encoded])?;
        ensure!(asms.len() == 1, "expected 1 asm, got {}", asms.len());
        Ok(asms.remove(0))
    }
}
