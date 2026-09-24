//! Test cases for compiling a BPF program to AArch64 machine code.
use bpf_asm::Inst;
use bpf_asm::types::{AddKAlu64, AddXAlu64, MulXAlu64, Reg};
use jitdemo::compile::compile;
use prim::b32;

/// `r0 = (r0 + r1) * r2`.
#[test]
fn test_compile() {
    let program = [
        Inst::AddXAlu64(AddXAlu64 {
            dst: Reg::R0,
            src: Reg::R1,
        }),
        Inst::MulXAlu64(MulXAlu64 {
            dst: Reg::R0,
            src: Reg::R2,
        }),
    ];
    assert_eq!(
        compile(&program).expect("program compiles"),
        vec![0x8b01_0000, 0x9b02_7c00]
    );
}

/// `r0 += 1`, which the compiler does not cover.
#[test]
fn test_rejects_uncovered_instruction() {
    let program = [Inst::AddKAlu64(AddKAlu64 {
        dst: Reg::R0,
        imm: b32::new(1).expect("immediate in range"),
    })];
    assert!(compile(&program).is_none());
}
