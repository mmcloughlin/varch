use anyhow::{Context, Result, ensure};
use capstone::arch::{BuildsCapstone, BuildsCapstoneEndian, arm64, bpf};

use crate::{Disassembler, Target};

#[derive(Debug)]
pub struct Capstone {
    inner: capstone::Capstone,
}

impl Capstone {
    pub fn new(target: Target) -> Result<Self> {
        let builder = capstone::Capstone::new();
        let inner = match target {
            Target::Aarch64 => builder.arm64().mode(arm64::ArchMode::Arm).build(),
            Target::BpfLittleEndian => builder
                .bpf()
                .mode(bpf::ArchMode::Ebpf)
                .endian(capstone::Endian::Little)
                .build(),
        };
        Ok(Self {
            inner: inner.context("building capstone instance")?,
        })
    }
}

impl Disassembler for Capstone {
    fn disassemble(&self, encoded: &[u8]) -> Result<String> {
        let insns = self
            .inner
            .disasm_all(encoded, 0)
            .context("capstone disassembly failed")?;
        ensure!(
            insns.len() == 1,
            "capstone returned {} instructions for {encoded:02x?}",
            insns.len(),
        );
        let insn = &insns[0];
        ensure!(
            insn.len() == encoded.len(),
            "capstone decoded {} of {} bytes for {encoded:02x?}",
            insn.len(),
            encoded.len(),
        );
        format_insn(insn)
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
        let cs = Capstone::new(Target::Aarch64).unwrap();
        let text = cs.disassemble(&[0x41, 0x04, 0x43, 0x8b]).unwrap();
        assert_eq!(text, "add x1, x2, x3, lsr #1");
    }

    #[test]
    fn disassemble_no_operands() {
        let cs = Capstone::new(Target::Aarch64).unwrap();
        let text = cs.disassemble(&[0x1f, 0x20, 0x03, 0xd5]).unwrap();
        assert_eq!(text, "nop");
    }

    #[test]
    fn disassemble_bpf() {
        let cs = Capstone::new(Target::BpfLittleEndian).unwrap();
        let text = cs
            .disassemble(&[0x0f, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00])
            .unwrap();
        assert_eq!(text, "add64 r0, r1");
    }

    #[test]
    fn disassemble_bpf_wide() {
        let cs = Capstone::new(Target::BpfLittleEndian).unwrap();
        let text = cs
            .disassemble(&[
                0x18, 0x01, 0x00, 0x00, 0x88, 0x77, 0x66, 0x55, 0x00, 0x00, 0x00, 0x00, 0x44, 0x33,
                0x22, 0x11,
            ])
            .unwrap();
        assert_eq!(text, "lddw r1, 0x1122334455667788");
    }

    #[test]
    fn disassemble_bpf_trailing_bytes() {
        let cs = Capstone::new(Target::BpfLittleEndian).unwrap();
        // A whole instruction, then the first half of a wide one.
        let result = cs.disassemble(&[
            0x0f, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x01, 0x00, 0x00, 0x88, 0x77,
            0x66, 0x55,
        ]);
        let message = format!("{:#}", result.unwrap_err());
        assert!(message.contains("8 of 16 bytes"), "{message}");
    }
}
