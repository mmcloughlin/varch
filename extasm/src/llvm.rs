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

impl Assembler for LlvmMc {
    fn assemble_all(&self, asm: &[&str]) -> Result<Vec<u32>> {
        let input = asm.join("\n");
        let pairs = run(&[], input, asm.len())?;
        Ok(pairs.into_iter().map(|(_, bits)| bits).collect())
    }
}

impl Disassembler for LlvmMc {
    fn disassemble_all(&self, bits: &[u32]) -> Result<Vec<String>> {
        let input = bits
            .iter()
            .map(|b| {
                let bytes = b.to_le_bytes();
                format!(
                    "0x{:02x} 0x{:02x} 0x{:02x} 0x{:02x}",
                    bytes[0], bytes[1], bytes[2], bytes[3]
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        let pairs = run(&["--disassemble"], input, bits.len())?;
        Ok(pairs.into_iter().map(|(asm, _)| asm).collect())
    }
}

fn run(extra_args: &[&str], input: String, expected_count: usize) -> Result<Vec<(String, u32)>> {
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

    let pairs = parse_encoding_lines(&output.stdout)?;
    ensure!(
        pairs.len() == expected_count,
        "llvm-mc returned {} entries for {} inputs",
        pairs.len(),
        expected_count
    );
    Ok(pairs)
}

fn parse_encoding_lines(stdout: &[u8]) -> Result<Vec<(String, u32)>> {
    let text = std::str::from_utf8(stdout).context("llvm-mc output not utf-8")?;
    text.lines()
        .filter_map(|line| line.split_once("// encoding: "))
        .map(|(asm, enc)| {
            let bits = parse_encoding(enc)?;
            Ok((normalize_asm(asm), bits))
        })
        .collect()
}

fn parse_encoding(s: &str) -> Result<u32> {
    let inner = s
        .trim()
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .with_context(|| format!("invalid encoding format: {s}"))?;
    let bytes = inner
        .split(',')
        .map(|hex| {
            let h = hex
                .trim()
                .strip_prefix("0x")
                .with_context(|| format!("invalid hex: {hex}"))?;
            u8::from_str_radix(h, 16).with_context(|| format!("invalid hex byte: {hex}"))
        })
        .collect::<Result<Vec<u8>>>()?;
    ensure!(bytes.len() == 4, "expected 4 bytes, got {}", bytes.len());
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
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
        let text = llvm.disassemble(0x8b430441).unwrap();
        assert_eq!(text, "add x1, x2, x3, lsr #1");
    }

    #[test]
    fn assemble() {
        let llvm = LlvmMc::new().unwrap();
        let bits = llvm.assemble("add x1, x2, x3, lsr #1").unwrap();
        assert_eq!(bits, 0x8b430441);
    }
}
