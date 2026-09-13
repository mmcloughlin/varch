//! Test cases for compiling a BPF program to AArch64 machine code.
use jitdemo::compile::compile;
use jitdemo::inst::{AddXAlu64, Inst, MulXAlu64, Reg};

/// `r0 = (r0 + r1) * r2`.
#[test]
fn test_compile() {
    let program = [
        Inst::AddXAlu64(AddXAlu64 {
            dst: Reg { num: 0 },
            src: Reg { num: 1 },
        }),
        Inst::MulXAlu64(MulXAlu64 {
            dst: Reg { num: 0 },
            src: Reg { num: 2 },
        }),
    ];
    assert_eq!(
        compile(&program).expect("program compiles"),
        vec![0x8b01_0000, 0x9b02_7c00]
    );
}

#[test]
fn test_rejects_unknown_register() {
    let program = [Inst::AddXAlu64(AddXAlu64 {
        dst: Reg { num: 11 },
        src: Reg { num: 0 },
    })];
    assert!(compile(&program).is_none());
}
