//! LLVM's assembler and disassembler.

use std::fmt::Write as _;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;

use anyhow::{Context, Result, anyhow, bail, ensure};
use itertools::{Itertools, zip_eq};
use serde::de::DeserializeOwned;

use crate::{
    Accepted, AssemblyText, BatchAssembler, BatchDisassembler, MachineCode, Rejected, Response,
    Target,
};

mod schema;

use schema::{DecodeStatus, DiagnosticKind};

const DRIVER_NAME: &str = "extasm-llvm";

/// LLVM's assembler and disassembler for one target.
#[derive(Debug)]
pub struct Llvm {
    driver: PathBuf,
    dialect: Dialect,
}

/// LLVM configuration options for a target.
#[derive(Debug, Clone, Copy)]
struct Dialect {
    triple: &'static str,
    features: Option<&'static str>,
}

impl From<Target> for Dialect {
    fn from(target: Target) -> Dialect {
        match target {
            Target::Aarch64 => Dialect {
                triple: "aarch64-none-elf",
                features: Some("+all"),
            },
            Target::BpfLittleEndian => Dialect {
                triple: "bpfel",
                features: None,
            },
        }
    }
}

/// LLVM's assembly text and encoding for an instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instruction {
    text: String,
    code: Vec<u8>,
}

impl AssemblyText for Instruction {
    fn assembly_text(&self) -> &str {
        &self.text
    }
}

impl MachineCode for Instruction {
    fn machine_code(&self) -> &[u8] {
        &self.code
    }
}

impl TryFrom<schema::PrintedInstruction> for Instruction {
    type Error = anyhow::Error;

    fn try_from(printed: schema::PrintedInstruction) -> Result<Self> {
        ensure!(
            printed.fixups == 0,
            "unresolved fixup in {:?}",
            printed.text
        );
        Ok(Self {
            text: printed.text,
            code: printed.encoding,
        })
    }
}

impl Llvm {
    /// LLVM's assembler and disassembler for `target`.
    ///
    /// Depends upon the `extasm-llvm` driver available at the specified path.
    pub fn new(driver: impl Into<PathBuf>, target: Target) -> Self {
        Self {
            driver: driver.into(),
            dialect: Dialect::from(target),
        }
    }

    fn run<T: DeserializeOwned>(&self, subcommand: &str, inputs: &[String]) -> Result<Vec<T>> {
        // Start the driver for the target.
        let mut command = Command::new(&self.driver);
        command
            .arg(subcommand)
            .arg(format!("--triple={}", self.dialect.triple));
        if let Some(features) = self.dialect.features {
            command.arg(format!("--mattr={features}"));
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("running {}", self.driver.display()))?;

        // Write stdin from a separate thread so the main thread can drain
        // stdout and stderr concurrently via wait_with_output. Without
        // this, large inputs or outputs (>64KiB pipe buffer) can deadlock.
        let mut stdin_text = String::new();
        for input in inputs {
            stdin_text.push_str(input);
            stdin_text.push('\n');
        }
        let mut child_stdin = child
            .stdin
            .take()
            .with_context(|| format!("{DRIVER_NAME} stdin missing"))?;
        let writer = thread::spawn(move || child_stdin.write_all(stdin_text.as_bytes()));

        let output = child
            .wait_with_output()
            .with_context(|| format!("waiting for {DRIVER_NAME}"))?;
        let writer_result = writer
            .join()
            .map_err(|_| anyhow!("stdin writer thread panicked"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            bail!("{DRIVER_NAME} {subcommand} failed: {stderr}");
        }
        writer_result.with_context(|| format!("writing to {DRIVER_NAME} stdin"))?;

        // Read the record for each input, in order.
        let stdout = String::from_utf8(output.stdout)
            .with_context(|| format!("{DRIVER_NAME} output not utf-8"))?;
        let records = stdout
            .lines()
            .map(|line| {
                serde_json::from_str(line)
                    .with_context(|| format!("reading {DRIVER_NAME} record {line}"))
            })
            .collect::<Result<Vec<T>>>()?;
        ensure!(
            records.len() == inputs.len(),
            "{DRIVER_NAME} wrote {} records for {} inputs",
            records.len(),
            inputs.len()
        );
        Ok(records)
    }
}

impl BatchAssembler for Llvm {
    type Output = Instruction;

    fn batch_assembly_responses<I>(&self, asm: I) -> Result<Vec<Response<Instruction>>>
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        // Check each input is one line.
        let mut lines = Vec::new();
        for line in asm {
            let line = line.as_ref();
            ensure!(
                !line.contains('\n'),
                "assembly {line:?} contains multiple lines"
            );
            lines.push(line.to_string());
        }

        // Respond to each line from the driver's record of it.
        let records = self.run("assemble", &lines)?;
        zip_eq(&lines, records)
            .map(|(line, record)| assembly_response(line, record))
            .collect()
    }
}

impl BatchDisassembler for Llvm {
    type Output = Instruction;

    fn batch_disassembly_responses<I>(&self, encoded: I) -> Result<Vec<Response<Instruction>>>
    where
        I: IntoIterator,
        I::Item: AsRef<[u8]>,
    {
        let encoded: Vec<I::Item> = encoded.into_iter().collect();

        // Write each input's bytes in hexadecimal.
        let mut inputs = Vec::with_capacity(encoded.len());
        for encoding in &encoded {
            let encoding = encoding.as_ref();
            ensure!(!encoding.is_empty(), "cannot disassemble an empty input");
            inputs.push(hex_from_bytes(encoding));
        }

        // Respond to each input from the driver's record of it.
        let records = self.run("disassemble", &inputs)?;
        zip_eq(&encoded, records)
            .map(|(encoding, record)| disassembly_response(encoding.as_ref(), record))
            .collect()
    }
}

fn assembly_response(line: &str, record: schema::Assembly) -> Result<Response<Instruction>> {
    ensure!(
        record.input == line,
        "expected {DRIVER_NAME} record for {line:?} but got one for {:?}",
        record.input
    );
    let mut error = false;
    let mut messages = Vec::new();
    for diagnostic in record.diagnostics {
        error |= diagnostic.kind == DiagnosticKind::Error;
        messages.push(diagnostic.message);
    }
    if error {
        ensure!(
            record.instructions.is_empty(),
            "LLVM reported an error for {line:?} but emitted {} instructions",
            record.instructions.len()
        );
        return Ok(Response::Rejected(Rejected { reasons: messages }));
    }
    let printed = record
        .instructions
        .into_iter()
        .exactly_one()
        .map_err(|instructions| {
            anyhow!(
                "expected 1 instruction for {line:?} but got {}",
                instructions.count()
            )
        })?;
    Ok(Response::Accepted(Accepted::with_warnings(
        Instruction::try_from(printed)?,
        messages,
    )))
}

fn disassembly_response(
    encoded: &[u8],
    record: schema::Disassembly,
) -> Result<Response<Instruction>> {
    ensure!(
        record.input == encoded,
        "expected {DRIVER_NAME} record for {encoded:02x?} but got one for {:02x?}",
        record.input
    );
    let (printed, warnings) = match (record.status, record.instruction) {
        (DecodeStatus::Success, Some(printed)) => (printed, Vec::new()),
        (DecodeStatus::SoftFail, Some(printed)) => (
            printed,
            vec!["disassemblable but invalid instruction".to_string()],
        ),
        (DecodeStatus::Fail, None) => {
            return Ok(Response::Rejected(Rejected {
                reasons: vec!["invalid instruction".to_string()],
            }));
        }
        (DecodeStatus::Success | DecodeStatus::SoftFail, None) | (DecodeStatus::Fail, Some(_)) => {
            bail!("{DRIVER_NAME} status for {encoded:02x?} disagrees with its instruction")
        }
    };
    ensure!(
        record.size == encoded.len(),
        "LLVM decoded {} of {} bytes for {encoded:02x?}",
        record.size,
        encoded.len(),
    );
    Ok(Response::Accepted(Accepted::with_warnings(
        Instruction::try_from(printed)?,
        warnings,
    )))
}

fn hex_from_bytes(bytes: &[u8]) -> String {
    let mut hex = String::with_capacity(2 * bytes.len());
    for byte in bytes {
        write!(hex, "{byte:02x}").unwrap();
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Assembler, Disassembler};

    fn extasm_llvm_path() -> PathBuf {
        std::env::var_os("VARCH_EXTASM_LLVM_PATH")
            .expect("VARCH_EXTASM_LLVM_PATH is not set")
            .into()
    }

    fn instruction(text: &str, code: &[u8]) -> Instruction {
        Instruction {
            text: text.to_string(),
            code: code.to_vec(),
        }
    }

    #[test]
    fn disassemble_bpf() {
        let llvm = Llvm::new(extasm_llvm_path(), Target::BpfLittleEndian);
        let text = llvm
            .disassemble(&[0x0f, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00])
            .unwrap();
        assert_eq!(text, "r0 += r1");
    }

    #[test]
    fn assemble_bpf() {
        let llvm = Llvm::new(extasm_llvm_path(), Target::BpfLittleEndian);
        let encoded = llvm.assemble("r0 += r1").unwrap();
        assert_eq!(encoded, [0x0f, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn disassemble_bpf_atomic_blocks() {
        let llvm = Llvm::new(extasm_llvm_path(), Target::BpfLittleEndian);
        // The first half of a wide instruction is rejected, not completed from the next input.
        let responses = llvm
            .disassembly_responses([
                [0x18, 0x01, 0x00, 0x00, 0x88, 0x77, 0x66, 0x55],
                [0x0f, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
            ])
            .unwrap();
        assert_eq!(
            responses,
            [
                Response::Rejected(Rejected {
                    reasons: vec!["invalid instruction".to_string()],
                }),
                Response::Accepted(Accepted::new(instruction(
                    "r0 += r1",
                    &[0x0f, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
                ))),
            ]
        );
    }

    #[test]
    fn disassemble_bpf_wide() {
        let llvm = Llvm::new(extasm_llvm_path(), Target::BpfLittleEndian);
        let text = llvm
            .disassemble(&[
                0x18, 0x01, 0x00, 0x00, 0x88, 0x77, 0x66, 0x55, 0x00, 0x00, 0x00, 0x00, 0x44, 0x33,
                0x22, 0x11,
            ])
            .unwrap();
        assert_eq!(text, "r1 = 1234605616436508552 ll");
    }

    #[test]
    fn assemble_bpf_wide() {
        let llvm = Llvm::new(extasm_llvm_path(), Target::BpfLittleEndian);
        let encoded = llvm.assemble("r1 = 0x1122334455667788 ll").unwrap();
        assert_eq!(
            encoded,
            [
                0x18, 0x01, 0x00, 0x00, 0x88, 0x77, 0x66, 0x55, 0x00, 0x00, 0x00, 0x00, 0x44, 0x33,
                0x22, 0x11,
            ]
        );
    }

    #[test]
    fn disassemble_mixed() {
        let llvm = Llvm::new(extasm_llvm_path(), Target::Aarch64);
        let words = [
            [0x20, 0x14, 0xc2, 0x9b],
            [0xff, 0xff, 0xff, 0xff],
            [0x41, 0x04, 0x43, 0x8b],
        ];
        let responses = llvm.disassembly_responses(words).unwrap();
        assert_eq!(
            responses,
            [
                // LLVM re-encodes UMULH with `Ra` set to all ones.
                Response::Accepted(Accepted::with_warnings(
                    instruction("umulh x0, x1, x2", &[0x20, 0x7c, 0xc2, 0x9b]),
                    vec!["disassemblable but invalid instruction".to_string()],
                )),
                Response::Rejected(Rejected {
                    reasons: vec!["invalid instruction".to_string()],
                }),
                Response::Accepted(Accepted::new(instruction(
                    "add x1, x2, x3, lsr #1",
                    &[0x41, 0x04, 0x43, 0x8b]
                ))),
            ]
        );

        // The batch responds as its inputs do one at a time.
        let singles: Vec<_> = words
            .iter()
            .map(|word| llvm.disassembly_response(word).unwrap())
            .collect();
        assert_eq!(responses, singles);
    }

    #[test]
    fn assemble_mixed() {
        let llvm = Llvm::new(extasm_llvm_path(), Target::Aarch64);
        let lines = ["zero {za0.d, za0.d}", "ldp x1, x1, [x3]", "add x1, x2, x3"];
        let responses = llvm.assembly_responses(lines).unwrap();
        assert_eq!(
            responses,
            [
                Response::Accepted(Accepted::with_warnings(
                    instruction("zero {za0.d}", &[0x01, 0x00, 0x08, 0xc0]),
                    vec![
                        "tile list not in ascending order".to_string(),
                        "duplicate tile in list".to_string(),
                    ],
                )),
                Response::Rejected(Rejected {
                    reasons: vec!["unpredictable LDP instruction, Rt2==Rt".to_string()],
                }),
                Response::Accepted(Accepted::new(instruction(
                    "add x1, x2, x3",
                    &[0x41, 0x00, 0x03, 0x8b]
                ))),
            ]
        );

        // The batch responds as its inputs do one at a time.
        let singles: Vec<_> = lines
            .iter()
            .map(|line| llvm.assembly_response(line).unwrap())
            .collect();
        assert_eq!(responses, singles);
    }

    #[test]
    fn assemble_after_movprfx() {
        let llvm = Llvm::new(extasm_llvm_path(), Target::Aarch64);
        // Each line is assembled on its own, so the prefix does not constrain the next.
        let responses = llvm
            .assembly_responses(["movprfx z0, z1", "cbhge w10, w20, #436"])
            .unwrap();
        assert_eq!(
            responses,
            [
                Response::Accepted(Accepted::new(instruction(
                    "movprfx z0, z1",
                    &[0x20, 0xbc, 0x20, 0x04]
                ))),
                Response::Accepted(Accepted::new(instruction(
                    "cbhge w10, w20, #436",
                    &[0xaa, 0xcd, 0x34, 0x74]
                ))),
            ]
        );
    }

    #[test]
    fn assemble_rejected() {
        let llvm = Llvm::new(extasm_llvm_path(), Target::Aarch64);
        let message = format!("{:#}", llvm.assemble("ldp x1, x1, [x3]").unwrap_err());
        assert!(message.contains("ldp x1, x1, [x3]"), "{message}");
        assert!(message.contains("unpredictable LDP"), "{message}");
    }

    #[test]
    fn assemble_two_instructions() {
        let llvm = Llvm::new(extasm_llvm_path(), Target::Aarch64);
        let result = llvm.assemble("add x1, x2, x3 ; add x4, x5, x6");
        let message = format!("{:#}", result.unwrap_err());
        assert!(message.contains("got 2"), "{message}");
    }

    #[test]
    fn assemble_multiline() {
        let llvm = Llvm::new(extasm_llvm_path(), Target::Aarch64);
        let result = llvm.assemble("add x1, x2, x3\nadd x4, x5, x6");
        let message = format!("{:#}", result.unwrap_err());
        assert!(message.contains("multiple lines"), "{message}");
    }

    #[test]
    fn assemble_fixup() {
        let llvm = Llvm::new(extasm_llvm_path(), Target::Aarch64);
        let message = format!("{:#}", llvm.assemble("b foo").unwrap_err());
        assert!(message.contains("fixup"), "{message}");
    }

    #[test]
    fn disassemble_two_instructions() {
        let llvm = Llvm::new(extasm_llvm_path(), Target::BpfLittleEndian);
        let result = llvm.disassemble(&[
            0x0f, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0f, 0x10, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00,
        ]);
        let message = format!("{:#}", result.unwrap_err());
        assert!(message.contains("8 of 16 bytes"), "{message}");
    }

    #[test]
    fn disassemble_empty() {
        let llvm = Llvm::new(extasm_llvm_path(), Target::Aarch64);
        let message = format!("{:#}", llvm.disassemble(&[]).unwrap_err());
        assert!(message.contains("empty input"), "{message}");
    }
}
