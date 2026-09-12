//! Third-party assemblers and disassemblers.

use anyhow::{Result, anyhow};

#[cfg(feature = "capstone")]
pub mod capstone;

#[cfg(feature = "llvm")]
pub mod llvm;

/// The instruction set a tool assembles or disassembles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Aarch64,
    /// BPF, encoded for a little-endian host.
    ///
    /// RFC 9669 Section 3.1 defines the encoding relative to the host's
    /// byte order: it fixes both the order of the two register fields and
    /// the byte order of the multi-byte fields.
    BpfLittleEndian,
}

pub trait Assembler {
    fn assemble(&self, asm: &str) -> Result<Vec<u8>>;

    fn assemble_all<I>(&self, asm: I) -> Result<Vec<Vec<u8>>>
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        asm.into_iter()
            .map(|one| self.assemble(one.as_ref()))
            .collect()
    }
}

/// An assembler that takes a batch of instructions at once.
pub trait BatchAssembler {
    fn assemble_batch<I>(&self, asm: I) -> Result<Vec<Vec<u8>>>
    where
        I: IntoIterator,
        I::Item: AsRef<str>;
}

impl<T: BatchAssembler> Assembler for T {
    fn assemble(&self, asm: &str) -> Result<Vec<u8>> {
        exactly_one(self.assemble_batch([asm])?)
    }

    fn assemble_all<I>(&self, asm: I) -> Result<Vec<Vec<u8>>>
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        self.assemble_batch(asm)
    }
}

pub trait Disassembler {
    fn disassemble(&self, encoded: &[u8]) -> Result<String>;

    fn disassemble_all<I>(&self, encoded: I) -> Result<Vec<String>>
    where
        I: IntoIterator,
        I::Item: AsRef<[u8]>,
    {
        encoded
            .into_iter()
            .map(|one| self.disassemble(one.as_ref()))
            .collect()
    }
}

/// A disassembler that takes a batch of instructions at once.
pub trait BatchDisassembler {
    fn disassemble_batch<I>(&self, encoded: I) -> Result<Vec<String>>
    where
        I: IntoIterator,
        I::Item: AsRef<[u8]>;
}

impl<T: BatchDisassembler> Disassembler for T {
    fn disassemble(&self, encoded: &[u8]) -> Result<String> {
        exactly_one(self.disassemble_batch([encoded])?)
    }

    fn disassemble_all<I>(&self, encoded: I) -> Result<Vec<String>>
    where
        I: IntoIterator,
        I::Item: AsRef<[u8]>,
    {
        self.disassemble_batch(encoded)
    }
}

fn exactly_one<T>(answers: Vec<T>) -> Result<T> {
    let [answer] = <[T; 1]>::try_from(answers)
        .map_err(|answers| anyhow!("expected 1 answer, got {}", answers.len()))?;
    Ok(answer)
}
