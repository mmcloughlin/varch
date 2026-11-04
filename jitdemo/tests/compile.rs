//! Test cases for compiling a BPF program to AArch64 machine code.
use bpf_asm::Inst;
use bpf_asm::types::{
    AddKAlu64, AddXAlu64, ExitKJmp, JaKJmp, MemBLdx, MemBSt, MemBStx, MemDwLdx, MemDwSt, MemDwStx,
    MemHLdx, MemHSt, MemHStx, MemWLdx, MemWSt, MemWStx, MovKAlu64, MulXAlu64, Reg,
};
use jitdemo::compile::{Code, compile};
use prim::{SignedI16InU16, b32};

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
        compile(&program),
        Some(Code {
            words: vec![0x8b01_0000, 0x9b02_7c00],
            starts: vec![0, 1, 2],
        })
    );
}

/// `r0 += 1`, which the compiler does not cover.
#[test]
fn test_rejects_uncovered_instruction() {
    let program = [Inst::AddKAlu64(AddKAlu64 {
        dst: Reg::R0,
        imm: b32::new(1).expect("immediate in range"),
    })];
    assert_eq!(compile(&program), None);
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
        compile(&program),
        Some(Code {
            words: vec![
                0xd280_0020,
                0xf2a8_0000,
                0xd280_0081,
                0xf2a0_0001,
                0x9b01_7c00
            ],
            starts: vec![0, 2, 4, 5],
        })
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
        compile(&program),
        Some(Code {
            words: vec![0x9280_0120, 0xf2bf_ffe0],
            starts: vec![0, 2],
        })
    );
}

/// `r0 = *(u8 *)(r1 + 2)`, `r0 = *(u16 *)(r1 + 3)`, `r0 = *(u32 *)(r1 + 4)`,
/// `r0 = *(u64 *)(r1 - 8)`.
#[test]
fn test_compile_load() {
    let program = [
        Inst::MemBLdx(MemBLdx {
            dst: Reg::R0,
            src: Reg::R1,
            offset: SignedI16InU16::new(2).expect("offset in range"),
        }),
        Inst::MemHLdx(MemHLdx {
            dst: Reg::R0,
            src: Reg::R1,
            offset: SignedI16InU16::new(3).expect("offset in range"),
        }),
        Inst::MemWLdx(MemWLdx {
            dst: Reg::R0,
            src: Reg::R1,
            offset: SignedI16InU16::new(4).expect("offset in range"),
        }),
        Inst::MemDwLdx(MemDwLdx {
            dst: Reg::R0,
            src: Reg::R1,
            offset: SignedI16InU16::new(-8).expect("offset in range"),
        }),
    ];
    assert_eq!(
        compile(&program),
        Some(Code {
            words: vec![0x3940_0820, 0x7840_3020, 0xb940_0420, 0xf85f_8020],
            starts: vec![0, 1, 2, 3, 4],
        })
    );
}

/// `*(u8 *)(r1 + 2) = r0`, `*(u16 *)(r1 + 3) = r0`, `*(u32 *)(r1 + 4) = r0`,
/// `*(u64 *)(r1 - 8) = r0`.
#[test]
fn test_compile_store() {
    let program = [
        Inst::MemBStx(MemBStx {
            dst: Reg::R1,
            offset: SignedI16InU16::new(2).expect("offset in range"),
            src: Reg::R0,
        }),
        Inst::MemHStx(MemHStx {
            dst: Reg::R1,
            offset: SignedI16InU16::new(3).expect("offset in range"),
            src: Reg::R0,
        }),
        Inst::MemWStx(MemWStx {
            dst: Reg::R1,
            offset: SignedI16InU16::new(4).expect("offset in range"),
            src: Reg::R0,
        }),
        Inst::MemDwStx(MemDwStx {
            dst: Reg::R1,
            offset: SignedI16InU16::new(-8).expect("offset in range"),
            src: Reg::R0,
        }),
    ];
    assert_eq!(
        compile(&program),
        Some(Code {
            words: vec![0x3900_0820, 0x7800_3020, 0xb900_0420, 0xf81f_8020],
            starts: vec![0, 1, 2, 3, 4],
        })
    );
}

/// `*(u8 *)(r1 + 2) = 0x11`, `*(u16 *)(r1 + 3) = 0x2211`,
/// `*(u32 *)(r1 + 4) = 0x44332211`, `*(u64 *)(r1 - 8) = -2`.
#[test]
fn test_compile_store_immediate() {
    let program = [
        Inst::MemBSt(MemBSt {
            dst: Reg::R1,
            offset: SignedI16InU16::new(2).expect("offset in range"),
            imm: b32::new(0x11).expect("immediate in range"),
        }),
        Inst::MemHSt(MemHSt {
            dst: Reg::R1,
            offset: SignedI16InU16::new(3).expect("offset in range"),
            imm: b32::new(0x2211).expect("immediate in range"),
        }),
        Inst::MemWSt(MemWSt {
            dst: Reg::R1,
            offset: SignedI16InU16::new(4).expect("offset in range"),
            imm: b32::new(0x4433_2211).expect("immediate in range"),
        }),
        Inst::MemDwSt(MemDwSt {
            dst: Reg::R1,
            offset: SignedI16InU16::new(-8).expect("offset in range"),
            imm: b32::new((-2i32).cast_unsigned()).expect("immediate in range"),
        }),
    ];
    assert_eq!(
        compile(&program),
        Some(Code {
            words: vec![
                0xd280_0230,
                0xf2a0_0010,
                0x3900_0830,
                0xd284_4230,
                0xf2a0_0010,
                0x7800_3030,
                0xd284_4230,
                0xf2a8_8670,
                0xb900_0430,
                0x9280_0030,
                0xf2bf_fff0,
                0xf81f_8030
            ],
            starts: vec![0, 3, 6, 9, 12],
        })
    );
}

/// `r1 = 0`, `goto +2`, `r2 = 0`, `exit`, `r0 = 0`, `goto -4`.
#[test]
fn test_compile_exit_not_last() {
    let program = [
        Inst::MovKAlu64(MovKAlu64 {
            dst: Reg::R1,
            imm: b32::new(0).expect("immediate in range"),
        }),
        Inst::JaKJmp(JaKJmp {
            offset: SignedI16InU16::new(2).expect("offset in range"),
        }),
        Inst::MovKAlu64(MovKAlu64 {
            dst: Reg::R2,
            imm: b32::new(0).expect("immediate in range"),
        }),
        Inst::ExitKJmp(ExitKJmp {}),
        Inst::MovKAlu64(MovKAlu64 {
            dst: Reg::R0,
            imm: b32::new(0).expect("immediate in range"),
        }),
        Inst::JaKJmp(JaKJmp {
            offset: SignedI16InU16::new(-4).expect("offset in range"),
        }),
    ];
    assert_eq!(
        compile(&program),
        Some(Code {
            words: vec![
                0xd280_0001,
                0xf2a0_0001,
                0x1400_0004,
                0xd280_0002,
                0xf2a0_0002,
                0xd65f_03c0,
                0xd280_0000,
                0xf2a0_0000,
                0x17ff_fffb
            ],
            starts: vec![0, 2, 3, 5, 6, 8, 9],
        })
    );
}

/// `r0 += r1`, `goto -2`, a jump back over the addition.
#[test]
fn test_compile_goto_back() {
    let program = [
        Inst::AddXAlu64(AddXAlu64 {
            dst: Reg::R0,
            src: Reg::R1,
        }),
        Inst::JaKJmp(JaKJmp {
            offset: SignedI16InU16::new(-2).expect("offset in range"),
        }),
    ];
    assert_eq!(
        compile(&program),
        Some(Code {
            words: vec![0x8b01_0000, 0x17ff_ffff],
            starts: vec![0, 1, 2],
        })
    );
}

/// `goto +1` as the only instruction, whose target has no entry.
#[test]
fn test_rejects_goto_past_end() {
    let program = [Inst::JaKJmp(JaKJmp {
        offset: SignedI16InU16::new(1).expect("offset in range"),
    })];
    assert_eq!(compile(&program), None);
}
