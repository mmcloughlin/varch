use anyhow::{Context, Result, ensure};
use capstone::arch::BuildsCapstone;
use capstone::arch::arm64::ArchMode;

use crate::Disassembler;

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
    fn disassemble_all(&self, bits: &[u32]) -> Result<Vec<String>> {
        let bytes: Vec<u8> = bits.iter().flat_map(|b| b.to_le_bytes()).collect();
        let insns = self
            .inner
            .disasm_all(&bytes, 0)
            .context("capstone disassembly failed")?;
        ensure!(
            insns.len() == bits.len(),
            "capstone returned {} instructions for {} inputs",
            insns.len(),
            bits.len()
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
    use crate::Disassembler;

    #[test]
    fn disassemble() {
        let cs = Capstone::new().unwrap();
        let text = cs.disassemble(0x8b430441).unwrap();
        assert_eq!(text, "add x1, x2, x3, lsr #1");
    }

    #[test]
    fn disassemble_no_operands() {
        let cs = Capstone::new().unwrap();
        let text = cs.disassemble(0xd503201f).unwrap();
        assert_eq!(text, "nop");
    }
}
