use anyhow::{Context, Result, ensure};
use capstone::arch::BuildsCapstone;
use capstone::arch::arm64::ArchMode;

use crate::Disassembler;

#[derive(Debug)]
pub struct Capstone {
    inner: capstone::Capstone,
}

impl Capstone {
    pub fn new() -> Result<Self> {
        let inner = capstone::Capstone::new()
            .arm64()
            .mode(ArchMode::Arm)
            .build()
            .context("building capstone instance")?;
        Ok(Self { inner })
    }
}

impl Disassembler for Capstone {
    fn disassemble_all<I>(&self, encoded: I) -> Result<Vec<String>>
    where
        I: IntoIterator,
        I::Item: AsRef<[u8]>,
    {
        let mut bytes = Vec::new();
        let mut count = 0;
        for one in encoded {
            bytes.extend_from_slice(one.as_ref());
            count += 1;
        }
        let insns = self
            .inner
            .disasm_all(&bytes, 0)
            .context("capstone disassembly failed")?;
        ensure!(
            insns.len() == count,
            "capstone returned {} instructions for {count} inputs",
            insns.len(),
        );
        insns.iter().map(format_insn).collect()
    }
}

fn format_insn(insn: &capstone::Insn) -> Result<String> {
    let mnemonic = insn.mnemonic().context("instruction missing mnemonic")?;
    Ok(match insn.op_str() {
        Some(op) if !op.is_empty() => format!("{mnemonic} {op}"),
        _ => mnemonic.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disassemble() {
        let cs = Capstone::new().unwrap();
        let text = cs.disassemble(&[0x41, 0x04, 0x43, 0x8b]).unwrap();
        assert_eq!(text, "add x1, x2, x3, lsr #1");
    }

    #[test]
    fn disassemble_no_operands() {
        let cs = Capstone::new().unwrap();
        let text = cs.disassemble(&[0x1f, 0x20, 0x03, 0xd5]).unwrap();
        assert_eq!(text, "nop");
    }
}
