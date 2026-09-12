use std::io::Write;
use std::process::{Command, Stdio};
use std::thread;

use anyhow::{Context, Result, anyhow, bail, ensure};

use crate::{BatchAssembler, BatchDisassembler, Target};

#[derive(Debug)]
pub struct LlvmMc {
    dialect: Dialect,
}

/// The `llvm-mc` options that select a target.
#[derive(Debug, Clone, Copy)]
struct Dialect {
    triple: &'static str,
    features: Option<&'static str>,
    comment_prefix: &'static str,
}

impl Dialect {
    fn of(target: Target) -> Dialect {
        // The comment prefix follows the object format, so the triple is
        // pinned rather than the architecture given.
        match target {
            Target::Aarch64 => Dialect {
                triple: "aarch64-none-elf",
                features: Some("+all"),
                comment_prefix: "//",
            },
            Target::BpfLittleEndian => Dialect {
                triple: "bpfel",
                features: None,
                comment_prefix: "#",
            },
        }
    }

    /// What precedes an instruction's bytes in `--show-encoding` output.
    fn marker(&self) -> String {
        format!("{} encoding: ", self.comment_prefix)
    }
}

impl LlvmMc {
    pub fn new(target: Target) -> Result<Self> {
        let status = Command::new("llvm-mc")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .context("llvm-mc not found on PATH")?;
        ensure!(status.success(), "llvm-mc --version returned non-zero");
        Ok(Self {
            dialect: Dialect::of(target),
        })
    }

    fn run(&self, extra_args: &[&str], input: String, expected_count: usize) -> Result<Vec<Line>> {
        let mut command = Command::new("llvm-mc");
        command
            .args(extra_args)
            .arg(format!("--triple={}", self.dialect.triple));
        if let Some(features) = self.dialect.features {
            command.arg(format!("--mattr={features}"));
        }
        let mut child = command
            .arg("--show-encoding")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("spawning llvm-mc")?;

        // Write stdin from a separate thread so the main thread can drain
        // stdout and stderr concurrently via wait_with_output. Without
        // this, large inputs or outputs (>64KiB pipe buffer) can deadlock.
        let mut child_stdin = child.stdin.take().context("llvm-mc stdin missing")?;
        let writer = thread::spawn(move || child_stdin.write_all(input.as_bytes()));

        let output = child.wait_with_output().context("waiting for llvm-mc")?;
        let writer_result = writer
            .join()
            .map_err(|_| anyhow!("stdin writer thread panicked"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            bail!("llvm-mc failed: {stderr}");
        }
        writer_result.context("writing to llvm-mc stdin")?;

        let lines = self.parse_encoding_lines(&output.stdout)?;
        ensure!(
            lines.len() == expected_count,
            "llvm-mc returned {} entries for {} inputs",
            lines.len(),
            expected_count
        );
        Ok(lines)
    }

    fn parse_encoding_lines(&self, stdout: &[u8]) -> Result<Vec<Line>> {
        let text = std::str::from_utf8(stdout).context("llvm-mc output not utf-8")?;
        let marker = self.dialect.marker();
        text.lines()
            .filter_map(|line| line.split_once(marker.as_str()))
            .map(|(asm, encoding)| {
                Ok(Line {
                    asm: normalize_asm(asm),
                    encoded: parse_encoding(encoding)?,
                })
            })
            .collect()
    }
}

/// One instruction as `--show-encoding` prints it.
struct Line {
    asm: String,
    encoded: Vec<u8>,
}

impl BatchAssembler for LlvmMc {
    fn assemble_batch<I>(&self, asm: I) -> Result<Vec<Vec<u8>>>
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        let asm: Vec<I::Item> = asm.into_iter().collect();
        let input = asm
            .iter()
            .map(AsRef::as_ref)
            .collect::<Vec<&str>>()
            .join("\n");
        let lines = self.run(&[], input, asm.len())?;
        Ok(lines.into_iter().map(|line| line.encoded).collect())
    }
}

impl BatchDisassembler for LlvmMc {
    fn disassemble_batch<I>(&self, encoded: I) -> Result<Vec<String>>
    where
        I: IntoIterator,
        I::Item: AsRef<[u8]>,
    {
        let encoded: Vec<I::Item> = encoded.into_iter().collect();
        let input = encoded
            .iter()
            .map(|one| print_encoding(one.as_ref()))
            .collect::<Vec<_>>()
            .join("\n");
        let lines = self.run(&["--disassemble"], input, encoded.len())?;
        Ok(lines.into_iter().map(|line| line.asm).collect())
    }
}

/// Encoding bytes in `llvm-mc`'s bracketed form.
///
/// The `--disassemble` mode treats `[<bytes>...]` as an atomic block.
fn print_encoding(encoded: &[u8]) -> String {
    let bytes = encoded
        .iter()
        .map(|byte| format!("0x{byte:02x}"))
        .collect::<Vec<_>>()
        .join(",");
    format!("[{bytes}]")
}

fn parse_encoding(s: &str) -> Result<Vec<u8>> {
    let inner = s
        .trim()
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .with_context(|| format!("invalid encoding format: {s}"))?;
    inner
        .split(',')
        .map(|hex| {
            let h = hex
                .trim()
                .strip_prefix("0x")
                .with_context(|| format!("invalid hex: {hex}"))?;
            u8::from_str_radix(h, 16).with_context(|| format!("invalid hex byte: {hex}"))
        })
        .collect()
}

fn normalize_asm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Assembler, Disassembler};

    #[test]
    fn disassemble() {
        let llvm = LlvmMc::new(Target::Aarch64).unwrap();
        let text = llvm.disassemble(&[0x41, 0x04, 0x43, 0x8b]).unwrap();
        assert_eq!(text, "add x1, x2, x3, lsr #1");
    }

    #[test]
    fn assemble() {
        let llvm = LlvmMc::new(Target::Aarch64).unwrap();
        let encoded = llvm.assemble("add x1, x2, x3, lsr #1").unwrap();
        assert_eq!(encoded, [0x41, 0x04, 0x43, 0x8b]);
    }

    #[test]
    fn disassemble_bpf() {
        let llvm = LlvmMc::new(Target::BpfLittleEndian).unwrap();
        let text = llvm
            .disassemble(&[0x0f, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00])
            .unwrap();
        assert_eq!(text, "r0 += r1");
    }

    #[test]
    fn assemble_bpf() {
        let llvm = LlvmMc::new(Target::BpfLittleEndian).unwrap();
        let encoded = llvm.assemble("r0 += r1").unwrap();
        assert_eq!(encoded, [0x0f, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn disassemble_bpf_batch() {
        let llvm = LlvmMc::new(Target::BpfLittleEndian).unwrap();
        let texts = llvm
            .disassemble_all([
                [0x0f, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
                [0x07, 0x01, 0x00, 0x00, 0xa0, 0x86, 0x01, 0x00],
            ])
            .unwrap();
        assert_eq!(texts, ["r0 += r1", "r1 += 100000"]);
    }

    #[test]
    fn disassemble_bpf_atomic_blocks() {
        let llvm = LlvmMc::new(Target::BpfLittleEndian).unwrap();
        // The first half of a wide instruction is refused, not completed from the next input.
        let result = llvm.disassemble_all([
            [0x18, 0x01, 0x00, 0x00, 0x88, 0x77, 0x66, 0x55],
            [0x0f, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        ]);
        let message = format!("{:#}", result.unwrap_err());
        assert!(
            message.contains("invalid instruction encoding"),
            "{message}"
        );
    }

    #[test]
    fn disassemble_bpf_wide() {
        let llvm = LlvmMc::new(Target::BpfLittleEndian).unwrap();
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
        let llvm = LlvmMc::new(Target::BpfLittleEndian).unwrap();
        let encoded = llvm.assemble("r1 = 0x1122334455667788 ll").unwrap();
        assert_eq!(
            encoded,
            [
                0x18, 0x01, 0x00, 0x00, 0x88, 0x77, 0x66, 0x55, 0x00, 0x00, 0x00, 0x00, 0x44, 0x33,
                0x22, 0x11,
            ]
        );
    }
}
