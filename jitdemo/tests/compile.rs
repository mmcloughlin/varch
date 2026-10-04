//! Test cases for compiling a BPF program to AArch64 machine code.
use bpf_asm::Inst;
use bpf_asm::types::{AddKAlu64, AddXAlu64, MovKAlu64, MulXAlu64, Reg};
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

/// `r0 = 0x40000001`, `r1 = 4`, `r0 *= r1`.
#[test]
fn test_compile_mov() {
    let program = [
        Inst::MovKAlu64(MovKAlu64 {
            dst: Reg::R0,
            imm: b32::new(0x4000_0001).expect("immediate in range"),
        }),
        Inst::MovKAlu64(MovKAlu64 {
            dst: Reg::R1,
            imm: b32::new(4).expect("immediate in range"),
        }),
        Inst::MulXAlu64(MulXAlu64 {
            dst: Reg::R0,
            src: Reg::R1,
        }),
    ];
    assert_eq!(
        compile(&program).expect("program compiles"),
        vec![
            0xd280_0020,
            0xf2a8_0000,
            0xd280_0081,
            0xf2a0_0001,
            0x9b01_7c00
        ]
    );
}

/// `r0 = -10`, whose immediate is negative.
#[test]
fn test_compile_mov_negative() {
    let program = [Inst::MovKAlu64(MovKAlu64 {
        dst: Reg::R0,
        imm: b32::new((-10i32).cast_unsigned()).expect("immediate in range"),
    })];
    assert_eq!(
        compile(&program).expect("program compiles"),
        vec![0x9280_0120, 0xf2bf_ffe0]
    );
}
