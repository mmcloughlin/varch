use std::io::Write;
use std::process::{Command, Stdio};
use std::thread;

use anyhow::{Context, Result, anyhow, bail, ensure};

use crate::{Assembler, Disassembler};

#[derive(Debug)]
pub struct LlvmMc;

impl LlvmMc {
    pub fn new() -> Result<Self> {
        let status = Command::new("llvm-mc")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .context("llvm-mc not found on PATH")?;
        ensure!(status.success(), "llvm-mc --version returned non-zero");
        Ok(Self)
    }
}

/// One instruction as `--show-encoding` prints it.
struct Line {
    asm: String,
    encoded: Vec<u8>,
}

impl Assembler for LlvmMc {
    fn assemble_all<I>(&self, asm: I) -> Result<Vec<Vec<u8>>>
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
        let lines = run(&[], input, asm.len())?;
        Ok(lines.into_iter().map(|line| line.encoded).collect())
    }
}

impl Disassembler for LlvmMc {
    fn disassemble_all<I>(&self, encoded: I) -> Result<Vec<String>>
    where
        I: IntoIterator,
        I::Item: AsRef<[u8]>,
    {
        let encoded: Vec<I::Item> = encoded.into_iter().collect();
        let input = encoded
            .iter()
            .map(|one| {
                one.as_ref()
                    .iter()
                    .map(|byte| format!("0x{byte:02x}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join("\n");
        let lines = run(&["--disassemble"], input, encoded.len())?;
        Ok(lines.into_iter().map(|line| line.asm).collect())
    }
}

fn run(extra_args: &[&str], input: String, expected_count: usize) -> Result<Vec<Line>> {
    // Pin the triple rather than just `--arch=aarch64` because the
    // comment character is host platform dependent.
    let mut child = Command::new("llvm-mc")
        .args(extra_args)
        .arg("--triple=aarch64-none-elf")
        .arg("--mattr=+all")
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

    let lines = parse_encoding_lines(&output.stdout)?;
    ensure!(
        lines.len() == expected_count,
        "llvm-mc returned {} entries for {} inputs",
        lines.len(),
        expected_count
    );
    Ok(lines)
}

fn parse_encoding_lines(stdout: &[u8]) -> Result<Vec<Line>> {
    let text = std::str::from_utf8(stdout).context("llvm-mc output not utf-8")?;
    text.lines()
        .filter_map(|line| line.split_once("// encoding: "))
        .map(|(asm, encoding)| {
            Ok(Line {
                asm: normalize_asm(asm),
                encoded: parse_encoding(encoding)?,
            })
        })
        .collect()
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

    #[test]
    fn disassemble() {
        let llvm = LlvmMc::new().unwrap();
        let text = llvm.disassemble(&[0x41, 0x04, 0x43, 0x8b]).unwrap();
        assert_eq!(text, "add x1, x2, x3, lsr #1");
    }

    #[test]
    fn assemble() {
        let llvm = LlvmMc::new().unwrap();
        let encoded = llvm.assemble("add x1, x2, x3, lsr #1").unwrap();
        assert_eq!(encoded, [0x41, 0x04, 0x43, 0x8b]);
    }
}
