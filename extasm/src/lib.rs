use anyhow::{Result, ensure};

#[cfg(feature = "capstone")]
pub mod capstone;

#[cfg(feature = "llvm")]
pub mod llvm;

pub trait Assembler {
    fn assemble_all(&self, asm: &[&str]) -> Result<Vec<u32>>;

    fn assemble(&self, asm: &str) -> Result<u32> {
        let bits = self.assemble_all(&[asm])?;
        ensure!(
            bits.len() == 1,
            "expected 1 bit pattern, got {}",
            bits.len()
        );
        Ok(bits[0])
    }
}

pub trait Disassembler {
    fn disassemble_all(&self, bits: &[u32]) -> Result<Vec<String>>;

    fn disassemble(&self, bits: u32) -> Result<String> {
        let mut asms = self.disassemble_all(&[bits])?;
        ensure!(asms.len() == 1, "expected 1 asm, got {}", asms.len());
        Ok(asms.remove(0))
    }
}
