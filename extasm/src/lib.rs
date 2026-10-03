//! Third-party assemblers and disassemblers.

#![deny(missing_docs)]

use std::fmt;

use anyhow::{Context, Result, anyhow, ensure};
use itertools::zip_eq;

#[cfg(feature = "capstone")]
pub mod capstone;

pub mod llvm;

/// The instruction set a tool assembles or disassembles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// AArch64's A64 instruction set.
    Aarch64,
    /// BPF, encoded for a little-endian host.
    ///
    /// RFC 9669 Section 3.1 defines the encoding relative to the host's
    /// byte order: it fixes both the order of the two register fields and
    /// the byte order of the multi-byte fields.
    BpfLittleEndian,
}

/// A tool's response to an input.
///
/// In some use cases, you may want to provide a tool with inputs that may be
/// rejected or raise warnings without treating them as fatal errors.  For
/// example, you may want to sweep through a batch of instruction encodings and
/// probe which are accepted and rejected.  This type captures the possible
/// responses from a tool: accepted with optional warnings, or rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Response<T> {
    /// The tool accepted the input.
    Accepted(Accepted<T>),
    /// The tool rejected the input.
    Rejected(Rejected),
}

/// A tool's acceptance of an input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accepted<T> {
    /// The tool's output for the input.
    pub value: T,
    /// The tool's warnings about the input.
    pub warnings: Vec<String>,
}

/// A tool's rejection of an input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejected {
    /// The tool's reasons for rejecting the input.
    pub reasons: Vec<String>,
}

impl<T> Response<T> {
    /// Convert to a `Result` whose error is the rejection.
    pub fn into_result(self) -> Result<Accepted<T>, Rejected> {
        match self {
            Response::Accepted(accepted) => Ok(accepted),
            Response::Rejected(rejected) => Err(rejected),
        }
    }
}

impl fmt::Display for Rejected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "rejected: {}", self.reasons.join("; "))
    }
}

impl std::error::Error for Rejected {}

impl<T> Accepted<T> {
    /// An input accepted cleanly.
    pub fn new(value: T) -> Self {
        Self::with_warnings(value, Vec::new())
    }

    /// An input accepted with the tool's warnings.
    pub fn with_warnings(value: T, warnings: Vec<String>) -> Self {
        Self { value, warnings }
    }
}

/// An instruction viewed as assembly text.
pub trait AssemblyText {
    /// The instruction's assembly text.
    fn assembly_text(&self) -> &str;
}

/// An instruction viewed as machine code.
pub trait MachineCode {
    /// The instruction's bytes in memory order.
    fn machine_code(&self) -> &[u8];
}

impl AssemblyText for String {
    fn assembly_text(&self) -> &str {
        self
    }
}

impl MachineCode for Vec<u8> {
    fn machine_code(&self) -> &[u8] {
        self
    }
}

/// An interface to an assembler tool.
pub trait Assembler {
    /// An instruction encoding returned by the tool.
    type Output: MachineCode;

    /// Invoke the assembler on a single instruction.
    fn assembly_response(&self, asm: &str) -> Result<Response<Self::Output>>;

    /// Invoke the assembler on multiple instructions.
    fn assembly_responses<I>(&self, asm: I) -> Result<Vec<Response<Self::Output>>>
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        asm.into_iter()
            .map(|one| self.assembly_response(one.as_ref()))
            .collect()
    }

    /// Assemble `asm` into machine code.
    fn assemble(&self, asm: &str) -> Result<Vec<u8>> {
        let accepted = self
            .assembly_response(asm)?
            .into_result()
            .with_context(|| format!("assembling {asm:?}"))?;
        Ok(accepted.value.machine_code().to_vec())
    }

    /// Assemble each input in `asm` into machine code.
    fn assemble_all<I>(&self, asm: I) -> Result<Vec<Vec<u8>>>
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        let asm: Vec<I::Item> = asm.into_iter().collect();
        let responses = self.assembly_responses(&asm)?;
        ensure!(
            responses.len() == asm.len(),
            "expected {} responses but got {}",
            asm.len(),
            responses.len()
        );
        zip_eq(&asm, responses)
            .map(|(one, response)| {
                let one = one.as_ref();
                let accepted = response
                    .into_result()
                    .with_context(|| format!("assembling {one:?}"))?;
                Ok(accepted.value.machine_code().to_vec())
            })
            .collect()
    }
}

/// An assembler that operates on a batch of instructions at once.
pub trait BatchAssembler {
    /// An instruction encoding returned by the tool.
    type Output: MachineCode;

    /// Invoke the assembler on a batch of instructions.
    fn batch_assembly_responses<I>(&self, asm: I) -> Result<Vec<Response<Self::Output>>>
    where
        I: IntoIterator,
        I::Item: AsRef<str>;
}

impl<T: BatchAssembler> Assembler for T {
    type Output = <T as BatchAssembler>::Output;

    fn assembly_response(&self, asm: &str) -> Result<Response<<T as BatchAssembler>::Output>> {
        exactly_one(self.batch_assembly_responses([asm])?)
    }

    fn assembly_responses<I>(&self, asm: I) -> Result<Vec<Response<<T as BatchAssembler>::Output>>>
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        self.batch_assembly_responses(asm)
    }
}

/// An interface to a disassembler tool.
pub trait Disassembler {
    /// An instruction's assembly text returned by the tool.
    type Output: AssemblyText;

    /// Invoke the disassembler on a single instruction encoding.
    fn disassembly_response(&self, encoded: &[u8]) -> Result<Response<Self::Output>>;

    /// Invoke the disassembler on multiple instruction encodings.
    fn disassembly_responses<I>(&self, encoded: I) -> Result<Vec<Response<Self::Output>>>
    where
        I: IntoIterator,
        I::Item: AsRef<[u8]>,
    {
        encoded
            .into_iter()
            .map(|one| self.disassembly_response(one.as_ref()))
            .collect()
    }

    /// Disassemble `encoded` into assembly text.
    fn disassemble(&self, encoded: &[u8]) -> Result<String> {
        let accepted = self
            .disassembly_response(encoded)?
            .into_result()
            .with_context(|| format!("disassembling {encoded:02x?}"))?;
        Ok(accepted.value.assembly_text().to_string())
    }

    /// Disassemble each input in `encoded` into assembly text.
    fn disassemble_all<I>(&self, encoded: I) -> Result<Vec<String>>
    where
        I: IntoIterator,
        I::Item: AsRef<[u8]>,
    {
        let encoded: Vec<I::Item> = encoded.into_iter().collect();
        let responses = self.disassembly_responses(&encoded)?;
        ensure!(
            responses.len() == encoded.len(),
            "expected {} responses but got {}",
            encoded.len(),
            responses.len()
        );
        zip_eq(&encoded, responses)
            .map(|(one, response)| {
                let one = one.as_ref();
                let accepted = response
                    .into_result()
                    .with_context(|| format!("disassembling {one:02x?}"))?;
                Ok(accepted.value.assembly_text().to_string())
            })
            .collect()
    }
}

/// A disassembler that takes a batch of instructions at once.
pub trait BatchDisassembler {
    /// An instruction's assembly text returned by the tool.
    type Output: AssemblyText;

    /// Invoke the disassembler on a batch of instruction encodings.
    fn batch_disassembly_responses<I>(&self, encoded: I) -> Result<Vec<Response<Self::Output>>>
    where
        I: IntoIterator,
        I::Item: AsRef<[u8]>;
}

impl<T: BatchDisassembler> Disassembler for T {
    type Output = <T as BatchDisassembler>::Output;

    fn disassembly_response(
        &self,
        encoded: &[u8],
    ) -> Result<Response<<T as BatchDisassembler>::Output>> {
        exactly_one(self.batch_disassembly_responses([encoded])?)
    }

    fn disassembly_responses<I>(
        &self,
        encoded: I,
    ) -> Result<Vec<Response<<T as BatchDisassembler>::Output>>>
    where
        I: IntoIterator,
        I::Item: AsRef<[u8]>,
    {
        self.batch_disassembly_responses(encoded)
    }
}

fn exactly_one<T>(responses: Vec<T>) -> Result<T> {
    let [response] = <[T; 1]>::try_from(responses)
        .map_err(|responses| anyhow!("expected 1 response but got {}", responses.len()))?;
    Ok(response)
}
