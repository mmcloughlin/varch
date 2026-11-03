//! Compiling a BPF conformance program to AArch64 code.

use std::fmt;

use bpf_asm::Inst;
use jitdemo::compile::compile;

/// A conformance program and the AArch64 code it compiles to.
#[derive(Debug)]
pub struct Compiled {
    /// The program as decoded BPF instructions.
    pub program: Vec<Inst>,
    /// The compiled AArch64 machine code.
    pub code: Vec<u32>,
}

impl Compiled {
    /// Compile a BPF program from its encoding.
    ///
    /// Returns a `Compiled` program if successful, otherwise reports the reason
    /// why it was skipped.
    pub fn new(words: &[u64]) -> Result<Compiled, Skip> {
        let program: Vec<Inst> = words
            .iter()
            .map(|&word| Inst::decode(word))
            .collect::<Option<_>>()
            .ok_or(Skip::NotDecoded)?;

        // Split off the trailing `exit`.
        //
        // The compiler does not lower `exit`, so the harness returns `r0` in
        // place of a trailing one.
        let [body @ .., Inst::ExitKJmp(_)] = program.as_slice() else {
            return Err(Skip::ExitNotLast);
        };
        let code = compile(body).ok_or(Skip::NotCompiled)?;
        Ok(Compiled {
            program,
            code: code.words,
        })
    }
}

/// Why a conformance program is skipped.
///
/// Each reason is a gap in the tools under test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skip {
    /// A word the BPF disassembler does not decode.
    NotDecoded,
    /// A last instruction other than `exit`.
    ///
    /// The compiler does not lower `exit`, and the harness returns in place of
    /// a trailing one only.
    ExitNotLast,
    /// An instruction the compiler does not compile.
    NotCompiled,
}

impl fmt::Display for Skip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Skip::NotDecoded => "not decoded",
            Skip::ExitNotLast => "exit not last",
            Skip::NotCompiled => "not compiled",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `mul64-reg`: `r0 = 0x40000001`, `r1 = 4`, `r0 *= r1`, `exit`.
    const MUL64_REG: [u64; 4] = [
        0x4000_0001_0000_00b7,
        0x0000_0004_0000_01b7,
        0x0000_0000_0000_102f,
        0x0000_0000_0000_0095,
    ];

    #[test]
    fn test_compiles_mul64_reg() {
        let compiled = Compiled::new(&MUL64_REG).unwrap();
        assert_eq!(
            compiled.code,
            [
                0xd280_0020,
                0xf2a8_0000,
                0xd280_0081,
                0xf2a0_0001,
                0x9b01_7c00
            ]
        );
    }

    /// `exit-not-last`: `r1 = 0`, `ja +2`, `r2 = 0`, `exit`, `r0 = 0`, `ja -4`.
    #[test]
    fn test_skips_exit_not_last() {
        let skip = Compiled::new(&[
            0x0000_0000_0000_01b7,
            0x0000_0000_0002_0005,
            0x0000_0000_0000_02b7,
            0x0000_0000_0000_0095,
            0x0000_0000_0000_00b7,
            0x0000_0000_fffc_0005,
        ])
        .unwrap_err();
        assert_eq!(skip, Skip::ExitNotLast);
    }

    /// `r0 += 1`, `exit`.
    #[test]
    fn test_skips_not_compiled() {
        let skip = Compiled::new(&[0x0000_0001_0000_0007, 0x0000_0000_0000_0095]).unwrap_err();
        assert_eq!(skip, Skip::NotCompiled);
    }

    #[test]
    fn test_skips_not_decoded() {
        let skip = Compiled::new(&[0x0000_0000_0000_00ff]).unwrap_err();
        assert_eq!(skip, Skip::NotDecoded);
    }
}
