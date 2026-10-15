use aarch64_asm::Inst;
use aarch64_asm::types::{
    Add32AddsubExt, Add32AddsubImm, Add64AddsubExt, Add64AddsubImm, Add64AddsubShift,
    Adds64AddsubShift, AddsubShift, And32LogImm, And32LogShift, And64LogImm, BOnlyBranchImm,
    BOnlyCondbranch, Bfm32mBitfield, Bfm64mBitfield, BlOnlyBranchImm, Cbnz32Compbranch,
    Cbnz64Compbranch, Cbz32Compbranch, Cbz64Compbranch, Ccmn32CondcmpImm, Ccmn32CondcmpReg,
    Ccmn64CondcmpImm, Ccmn64CondcmpReg, Ccmp32CondcmpImm, Ccmp32CondcmpReg, Ccmp64CondcmpImm,
    Ccmp64CondcmpReg, Cond, Csel64Condsel, Extend, Extr32Extract, Extr64Extract, ImmShift,
    IndexAmount1, IndexAmount2, IndexAmount3, IndexExtend, Ldnp64LdstnapairOffs, Ldp32LdstpairOff,
    Ldp32LdstpairPost, Ldp32LdstpairPre, Ldp64LdstpairOff, Ldp64LdstpairPost, Ldp64LdstpairPre,
    Ldpsw64LdstpairOff, Ldpsw64LdstpairPost, Ldpsw64LdstpairPre, Ldr32LdstImmpost, Ldr32LdstImmpre,
    Ldr32LdstRegoff, Ldr32Loadlit, Ldr64LdstImmpost, Ldr64LdstImmpre, Ldr64LdstPos,
    Ldr64LdstRegoff, Ldr64Loadlit, Ldrb32LdstImmpost, Ldrb32LdstImmpre, Ldrb32LdstPos,
    Ldrh32LdstImmpost, Ldrh32LdstImmpre, Ldrh32LdstRegoff, Ldrsb32LdstImmpost, Ldrsb32LdstImmpre,
    Ldrsb64LdstImmpost, Ldrsb64LdstImmpre, Ldrsh32LdstImmpost, Ldrsh32LdstImmpre,
    Ldrsh32LdstRegoff, Ldrsh64LdstImmpost, Ldrsh64LdstImmpre, Ldrsh64LdstRegoff,
    Ldrsw64LdstImmpost, Ldrsw64LdstImmpre, Ldrsw64LdstRegoff, Ldrsw64Loadlit, Ldur64LdstUnscaled,
    LdxpLp64Ldstexclp, LogicalImmediate32, LogicalImmediate64, Madd64aDp3src, Movk32Movewide,
    Movk64Movewide, Movn32Movewide, Movn64Movewide, Movz32Movewide, Movz64Movewide, PrefetchOp,
    PrefetchOpIr, PrfmPLdstPos, PrfmPLoadlit, PrfumPLdstUnscaled, Sbfm32mBitfield, Sbfm64mBitfield,
    Shift, StlxpSp32Ldstexclp, Stp32LdstpairPost, Stp32LdstpairPre, Stp64LdstpairOff,
    Stp64LdstpairPost, Stp64LdstpairPre, Str32LdstImmpost, Str32LdstImmpre, Str32LdstRegoff,
    Str64LdstImmpost, Str64LdstImmpre, Str64LdstRegoff, Strb32LdstImmpost, Strb32LdstImmpre,
    Strh32LdstImmpost, Strh32LdstImmpre, Strh32LdstRegoff, StxrSr64Ldstexclr, StxrbSr32Ldstexclr,
    Subs32sAddsubImm, Ubfm32mBitfield, Ubfm64mBitfield, UdfOnlyPermUndef, Umulh64Dp3src,
};
use std::path::PathBuf;

use extasm::llvm::Llvm;
use extasm::{Assembler, Target};
use prim::{
    ScaledU8InU8, ScaledU16InU16, SignedI16InU8, SignedI16InU16, SignedI32InU32, U8Max, U16Max, b4,
    b5, b6, b16,
};

mod common;

use common::{assembly_text, gpr, gpr_sp};

fn diff_cases() -> Vec<Inst> {
    [
        data_processing_immediate_cases(),
        control_cases(),
        data_processing_register_cases(),
        load_store_cases(),
        writeback_cases(),
        register_offset_cases(),
        prefetch_cases(),
        reserved_cases(),
    ]
    .concat()
}

fn data_processing_immediate_cases() -> Vec<Inst> {
    let mut cases = vec![
        Inst::Add64AddsubImm(Add64AddsubImm {
            xd: gpr_sp(1),
            xn: gpr_sp(2),
            imm: U16Max::new(0xabc).expect("imm12 in range"),
            shift: ImmShift::Lsl0,
        }),
        Inst::Add64AddsubImm(Add64AddsubImm {
            xd: gpr_sp(3),
            xn: gpr_sp(31),
            imm: U16Max::new(0x123).expect("imm12 in range"),
            shift: ImmShift::Lsl12,
        }),
        Inst::Add32AddsubImm(Add32AddsubImm {
            wd: gpr_sp(31),
            wn: gpr_sp(31),
            imm: U16Max::new(0xfff).expect("imm12 in range"),
            shift: ImmShift::Lsl12,
        }),
        Inst::Subs32sAddsubImm(Subs32sAddsubImm {
            wd: gpr(1),
            wn: gpr_sp(31),
            imm: U16Max::new(1).expect("imm12 in range"),
            shift: ImmShift::Lsl0,
        }),
        Inst::And64LogImm(And64LogImm {
            xd: gpr_sp(31),
            xn: gpr(31),
            imm: LogicalImmediate64::from_u64(0xff).expect("valid logical immediate"),
        }),
        Inst::And64LogImm(And64LogImm {
            xd: gpr_sp(5),
            xn: gpr(6),
            imm: LogicalImmediate64::from_u64(0x0f0f_0f0f_0f0f_0f0f)
                .expect("valid logical immediate"),
        }),
        Inst::And64LogImm(And64LogImm {
            xd: gpr_sp(1),
            xn: gpr(2),
            imm: LogicalImmediate64::from_u64(0xffff_ffff_ffff_fffe)
                .expect("valid logical immediate"),
        }),
        Inst::And32LogImm(And32LogImm {
            wd: gpr_sp(31),
            wn: gpr(31),
            imm: LogicalImmediate32::from_u32(0xff).expect("valid logical immediate"),
        }),
        Inst::And32LogImm(And32LogImm {
            wd: gpr_sp(5),
            wn: gpr(6),
            imm: LogicalImmediate32::from_u32(0x0f0f_0f0f).expect("valid logical immediate"),
        }),
        Inst::And32LogImm(And32LogImm {
            wd: gpr_sp(1),
            wn: gpr(2),
            imm: LogicalImmediate32::from_u32(0xffff_fffe).expect("valid logical immediate"),
        }),
    ];

    // 64-bit MOVZ, MOVN and MOVK: Rd, a 16-bit immediate and a shift of 0, 16, 32 or 48.
    for (d, imm, shift) in [
        (0, 0, 0),
        (31, 0xffff, 48),
        (1, 0x1234, 16),
        (2, 0x8000, 32),
    ] {
        let xd = gpr(d);
        let imm = b16::new(imm).expect("imm16 in range");
        let shift = ScaledU8InU8::new(shift).expect("shift in range");
        cases.extend([
            Inst::Movz64Movewide(Movz64Movewide { xd, imm, shift }),
            Inst::Movn64Movewide(Movn64Movewide { xd, imm, shift }),
            Inst::Movk64Movewide(Movk64Movewide { xd, imm, shift }),
        ]);
    }

    // 32-bit MOVZ, MOVN and MOVK: Wd, a 16-bit immediate and a shift of 0 or 16.
    for (d, imm, shift) in [(0, 0, 0), (31, 0xffff, 16), (1, 0x1234, 16), (2, 0x8000, 0)] {
        let wd = gpr(d);
        let imm = b16::new(imm).expect("imm16 in range");
        let shift = ScaledU8InU8::new(shift).expect("shift in range");
        cases.extend([
            Inst::Movz32Movewide(Movz32Movewide { wd, imm, shift }),
            Inst::Movn32Movewide(Movn32Movewide { wd, imm, shift }),
            Inst::Movk32Movewide(Movk32Movewide { wd, imm, shift }),
        ]);
    }

    // 64-bit EXTR: Rd, Rn, Rm and a bit position from 0 to 63.
    for (d, n, m, lsb) in [(0, 31, 1, 0), (31, 0, 30, 63), (3, 3, 3, 13)] {
        cases.push(Inst::Extr64Extract(Extr64Extract {
            xd: gpr(d),
            xn: gpr(n),
            xm: gpr(m),
            lsb: b6::new(lsb).expect("lsb in range"),
        }));
    }

    // 32-bit EXTR: Wd, Wn, Wm and a bit position from 0 to 31.
    for (d, n, m, lsb) in [(0, 31, 1, 0), (31, 0, 30, 31), (3, 3, 3, 13)] {
        cases.push(Inst::Extr32Extract(Extr32Extract {
            wd: gpr(d),
            wn: gpr(n),
            wm: gpr(m),
            lsb: b5::new(lsb).expect("lsb in range"),
        }));
    }

    // 64-bit BFM, SBFM and UBFM: Rd, Rn, a rotate and a bit number from 0 to 63.
    for (d, n, immr, imms) in [(0, 31, 0, 63), (31, 0, 63, 0), (3, 3, 61, 60)] {
        let xd = gpr(d);
        let xn = gpr(n);
        let immr = b6::new(immr).expect("immr in range");
        let imms = b6::new(imms).expect("imms in range");
        cases.extend([
            Inst::Bfm64mBitfield(Bfm64mBitfield { xd, xn, immr, imms }),
            Inst::Sbfm64mBitfield(Sbfm64mBitfield { xd, xn, immr, imms }),
            Inst::Ubfm64mBitfield(Ubfm64mBitfield { xd, xn, immr, imms }),
        ]);
    }

    // 32-bit BFM, SBFM and UBFM: Wd, Wn, a rotate and a bit number from 0 to 31.
    for (d, n, immr, imms) in [(0, 31, 0, 31), (31, 0, 31, 0), (3, 3, 29, 28)] {
        let wd = gpr(d);
        let wn = gpr(n);
        let immr = b5::new(immr).expect("immr in range");
        let imms = b5::new(imms).expect("imms in range");
        cases.extend([
            Inst::Bfm32mBitfield(Bfm32mBitfield { wd, wn, immr, imms }),
            Inst::Sbfm32mBitfield(Sbfm32mBitfield { wd, wn, immr, imms }),
            Inst::Ubfm32mBitfield(Ubfm32mBitfield { wd, wn, immr, imms }),
        ]);
    }
    cases
}

fn control_cases() -> Vec<Inst> {
    let mut cases = Vec::new();

    // B and BL: an offset, a multiple of 4 from -134217728 to 134217724.
    for label in [0, 4, -4, -134217728, 134217724] {
        let label = SignedI32InU32::new(label).expect("offset in range");
        cases.extend([
            Inst::BOnlyBranchImm(BOnlyBranchImm { label }),
            Inst::BlOnlyBranchImm(BlOnlyBranchImm { label }),
        ]);
    }

    // B.cond: a condition and an offset, a multiple of 4 from -1048576 to 1048572.
    for (cond, label) in [
        (Cond::Eq, 0),
        (Cond::Ne, 4),
        (Cond::Ge, -4),
        (Cond::Al, -1048576),
        (Cond::Nv, 1048572),
    ] {
        let label = SignedI32InU32::new(label).expect("offset in range");
        cases.push(Inst::BOnlyCondbranch(BOnlyCondbranch { cond, label }));
    }

    // CBZ and CBNZ: Rt and an offset, a multiple of 4 from -1048576 to 1048572.
    for (t, label) in [(0, 0), (31, 4), (1, -4), (30, -1048576), (2, 1048572)] {
        let label = SignedI32InU32::new(label).expect("offset in range");
        cases.extend([
            Inst::Cbz32Compbranch(Cbz32Compbranch { wt: gpr(t), label }),
            Inst::Cbz64Compbranch(Cbz64Compbranch { xt: gpr(t), label }),
            Inst::Cbnz32Compbranch(Cbnz32Compbranch { wt: gpr(t), label }),
            Inst::Cbnz64Compbranch(Cbnz64Compbranch { xt: gpr(t), label }),
        ]);
    }
    cases
}

fn data_processing_register_cases() -> Vec<Inst> {
    let mut cases = vec![
        Inst::Add64AddsubShift(Add64AddsubShift {
            xd: gpr(1),
            xn: gpr(2),
            xm: gpr(31),
            shift: AddsubShift::Lsr,
            amount: U8Max::new(1).expect("amount in range"),
        }),
        Inst::Adds64AddsubShift(Adds64AddsubShift {
            xd: gpr(1),
            xn: gpr(2),
            xm: gpr(31),
            shift: AddsubShift::Lsr,
            amount: U8Max::new(1).expect("amount in range"),
        }),
        Inst::And32LogShift(And32LogShift {
            wd: gpr(1),
            wn: gpr(2),
            wm: gpr(31),
            shift: Shift::Lsr,
            amount: U8Max::new(1).expect("in range"),
        }),
        Inst::Add64AddsubExt(Add64AddsubExt {
            xd: gpr_sp(1),
            xn: gpr_sp(2),
            m: gpr(3),
            extend: Extend::Uxtw,
            amount: U8Max::new(2).expect("in range"),
        }),
        Inst::Add64AddsubExt(Add64AddsubExt {
            xd: gpr_sp(5),
            xn: gpr_sp(6),
            m: gpr(7),
            extend: Extend::Uxtx,
            amount: U8Max::new(3).expect("in range"),
        }),
        Inst::Add64AddsubExt(Add64AddsubExt {
            xd: gpr_sp(31),
            xn: gpr_sp(2),
            m: gpr(3),
            extend: Extend::Uxtb,
            amount: U8Max::new(0).expect("in range"),
        }),
        Inst::Add64AddsubExt(Add64AddsubExt {
            xd: gpr_sp(1),
            xn: gpr_sp(31),
            m: gpr(31),
            extend: Extend::Sxth,
            amount: U8Max::new(4).expect("in range"),
        }),
        Inst::Add64AddsubExt(Add64AddsubExt {
            xd: gpr_sp(1),
            xn: gpr_sp(2),
            m: gpr(3),
            extend: Extend::Sxtx,
            amount: U8Max::new(1).expect("in range"),
        }),
        Inst::Add32AddsubExt(Add32AddsubExt {
            wd: gpr_sp(1),
            wn: gpr_sp(31),
            wm: gpr(2),
            extend: Extend::Uxtw,
            amount: U8Max::new(0).expect("in range"),
        }),
        Inst::Add32AddsubExt(Add32AddsubExt {
            wd: gpr_sp(31),
            wn: gpr_sp(3),
            wm: gpr(31),
            extend: Extend::Sxth,
            amount: U8Max::new(4).expect("in range"),
        }),
        Inst::Umulh64Dp3src(Umulh64Dp3src {
            xd: gpr(3),
            xn: gpr(5),
            xm: gpr(7),
        }),
        Inst::Umulh64Dp3src(Umulh64Dp3src {
            xd: gpr(31),
            xn: gpr(31),
            xm: gpr(31),
        }),
        Inst::Madd64aDp3src(Madd64aDp3src {
            xd: gpr(1),
            xn: gpr(2),
            xm: gpr(3),
            xa: gpr(4),
        }),
        Inst::Madd64aDp3src(Madd64aDp3src {
            xd: gpr(0),
            xn: gpr(0),
            xm: gpr(0),
            xa: gpr(31),
        }),
        Inst::Madd64aDp3src(Madd64aDp3src {
            xd: gpr(31),
            xn: gpr(31),
            xm: gpr(31),
            xa: gpr(31),
        }),
    ];
    cases.extend(Cond::ALL.map(|cond| {
        Inst::Csel64Condsel(Csel64Condsel {
            xd: gpr(1),
            xn: gpr(2),
            xm: gpr(31),
            cond,
        })
    }));

    // CCMP and CCMN with an immediate: Rn, the immediate and the flags at each end.
    for (n, imm, nzcv, cond) in [
        (0, 31, 15, Cond::Al),
        (31, 0, 0, Cond::Nv),
        (1, 2, 4, Cond::Ne),
    ] {
        let imm = b5::new(imm).expect("imm in range");
        let nzcv = b4::new(nzcv).expect("nzcv in range");
        cases.extend([
            Inst::Ccmp64CondcmpImm(Ccmp64CondcmpImm {
                xn: gpr(n),
                imm,
                nzcv,
                cond,
            }),
            Inst::Ccmn64CondcmpImm(Ccmn64CondcmpImm {
                xn: gpr(n),
                imm,
                nzcv,
                cond,
            }),
            Inst::Ccmp32CondcmpImm(Ccmp32CondcmpImm {
                wn: gpr(n),
                imm,
                nzcv,
                cond,
            }),
            Inst::Ccmn32CondcmpImm(Ccmn32CondcmpImm {
                wn: gpr(n),
                imm,
                nzcv,
                cond,
            }),
        ]);
    }

    // CCMP and CCMN with a register: Rn, Rm and the flags at each end.
    for (n, m, nzcv, cond) in [
        (0, 31, 15, Cond::Al),
        (31, 0, 0, Cond::Nv),
        (1, 2, 4, Cond::Ne),
    ] {
        let nzcv = b4::new(nzcv).expect("nzcv in range");
        cases.extend([
            Inst::Ccmp64CondcmpReg(Ccmp64CondcmpReg {
                xn: gpr(n),
                xm: gpr(m),
                nzcv,
                cond,
            }),
            Inst::Ccmn64CondcmpReg(Ccmn64CondcmpReg {
                xn: gpr(n),
                xm: gpr(m),
                nzcv,
                cond,
            }),
            Inst::Ccmp32CondcmpReg(Ccmp32CondcmpReg {
                wn: gpr(n),
                wm: gpr(m),
                nzcv,
                cond,
            }),
            Inst::Ccmn32CondcmpReg(Ccmn32CondcmpReg {
                wn: gpr(n),
                wm: gpr(m),
                nzcv,
                cond,
            }),
        ]);
    }
    cases
}

fn load_store_cases() -> Vec<Inst> {
    let mut cases = vec![
        Inst::Ldr64LdstPos(Ldr64LdstPos {
            xt: gpr(1),
            xn: gpr_sp(2),
            pimm: ScaledU16InU16::new(16).expect("offset in range"),
        }),
        Inst::Ldr64LdstPos(Ldr64LdstPos {
            xt: gpr(31),
            xn: gpr_sp(31),
            pimm: ScaledU16InU16::new(32760).expect("offset in range"),
        }),
        Inst::Ldr64LdstPos(Ldr64LdstPos {
            xt: gpr(0),
            xn: gpr_sp(0),
            pimm: ScaledU16InU16::new(0).expect("offset in range"),
        }),
        Inst::Ldrb32LdstPos(Ldrb32LdstPos {
            wt: gpr(1),
            xn: gpr_sp(2),
            pimm: U16Max::new(16).expect("offset in range"),
        }),
        Inst::Ldrb32LdstPos(Ldrb32LdstPos {
            wt: gpr(31),
            xn: gpr_sp(31),
            pimm: U16Max::new(4095).expect("offset in range"),
        }),
        Inst::Ldrb32LdstPos(Ldrb32LdstPos {
            wt: gpr(0),
            xn: gpr_sp(0),
            pimm: U16Max::new(0).expect("offset in range"),
        }),
        Inst::Ldur64LdstUnscaled(Ldur64LdstUnscaled {
            xt: gpr(1),
            xn: gpr_sp(2),
            simm: SignedI16InU16::new(-8).expect("offset in range"),
        }),
        Inst::Ldur64LdstUnscaled(Ldur64LdstUnscaled {
            xt: gpr(31),
            xn: gpr_sp(31),
            simm: SignedI16InU16::new(-256).expect("offset in range"),
        }),
        Inst::Ldur64LdstUnscaled(Ldur64LdstUnscaled {
            xt: gpr(0),
            xn: gpr_sp(0),
            simm: SignedI16InU16::new(255).expect("offset in range"),
        }),
        Inst::Ldur64LdstUnscaled(Ldur64LdstUnscaled {
            xt: gpr(1),
            xn: gpr_sp(2),
            simm: SignedI16InU16::new(0).expect("offset in range"),
        }),
        Inst::LdxpLp64Ldstexclp(LdxpLp64Ldstexclp {
            xt1: gpr(1),
            xt2: gpr(2),
            xn: gpr_sp(3),
        }),
        Inst::LdxpLp64Ldstexclp(LdxpLp64Ldstexclp {
            xt1: gpr(31),
            xt2: gpr(0),
            xn: gpr_sp(31),
        }),
        Inst::StxrSr64Ldstexclr(StxrSr64Ldstexclr {
            ws: gpr(1),
            xt: gpr(2),
            xn: gpr_sp(3),
        }),
        Inst::StxrSr64Ldstexclr(StxrSr64Ldstexclr {
            ws: gpr(31),
            xt: gpr(30),
            xn: gpr_sp(31),
        }),
        Inst::StxrbSr32Ldstexclr(StxrbSr32Ldstexclr {
            ws: gpr(4),
            wt: gpr(5),
            xn: gpr_sp(6),
        }),
        Inst::StlxpSp32Ldstexclp(StlxpSp32Ldstexclp {
            ws: gpr(1),
            wt1: gpr(2),
            wt2: gpr(3),
            xn: gpr_sp(4),
        }),
    ];

    // 64-bit LDP, STP and LDNP: Rt, Rt2, Rn and an offset, a multiple of 8 from -512 to 504.
    for (t1, t2, n, imm) in [
        (1, 2, 3, -512),
        (1, 2, 3, 504),
        (31, 0, 31, 0),
        (5, 6, 7, -8),
    ] {
        let (xt1, xt2, xn) = (gpr(t1), gpr(t2), gpr_sp(n));
        let imm = SignedI16InU8::new(imm).expect("offset in range");
        cases.extend([
            Inst::Ldp64LdstpairOff(Ldp64LdstpairOff { xt1, xt2, xn, imm }),
            Inst::Stp64LdstpairOff(Stp64LdstpairOff { xt1, xt2, xn, imm }),
            Inst::Ldnp64LdstnapairOffs(Ldnp64LdstnapairOffs { xt1, xt2, xn, imm }),
        ]);
    }

    // 32-bit LDP and LDPSW: Rt, Rt2, Rn and an offset, a multiple of 4 from -256 to 252.
    for (t1, t2, n, imm) in [(1, 2, 31, -256), (1, 2, 3, 252), (31, 0, 0, 4)] {
        let (t1, t2, xn) = (gpr(t1), gpr(t2), gpr_sp(n));
        let imm = SignedI16InU8::new(imm).expect("offset in range");
        cases.extend([
            Inst::Ldp32LdstpairOff(Ldp32LdstpairOff {
                wt1: t1,
                wt2: t2,
                xn,
                imm,
            }),
            Inst::Ldpsw64LdstpairOff(Ldpsw64LdstpairOff {
                xt1: t1,
                xt2: t2,
                xn,
                imm,
            }),
        ]);
    }

    // LDR and LDRSW (literal): Rt and an offset, a multiple of 4 from -1048576 to 1048572.
    for (t, label) in [(0, 0), (31, 4), (1, -4), (30, -1048576), (2, 1048572)] {
        let label = SignedI32InU32::new(label).expect("offset in range");
        cases.extend([
            Inst::Ldr32Loadlit(Ldr32Loadlit { wt: gpr(t), label }),
            Inst::Ldr64Loadlit(Ldr64Loadlit { xt: gpr(t), label }),
            Inst::Ldrsw64Loadlit(Ldrsw64Loadlit { xt: gpr(t), label }),
        ]);
    }
    cases
}

fn writeback_cases() -> Vec<Inst> {
    let mut cases = Vec::new();

    // Pre- and post-indexed loads and stores: Rt, Rn and an offset from -256 to 255.
    //
    // Rt and Rn differ unless both are 31. Writing the base back over the
    // transfer register is constrained unpredictable, and LLVM rejects it.
    for (t, n, simm) in [(1, 2, -8), (0, 31, -256), (31, 0, 255), (31, 31, 0)] {
        let (t, xn) = (gpr(t), gpr_sp(n));
        let simm = SignedI16InU16::new(simm).expect("offset in range");
        cases.extend([
            Inst::Ldr64LdstImmpre(Ldr64LdstImmpre { xt: t, xn, simm }),
            Inst::Ldr64LdstImmpost(Ldr64LdstImmpost { xt: t, xn, simm }),
            Inst::Ldr32LdstImmpre(Ldr32LdstImmpre { wt: t, xn, simm }),
            Inst::Ldr32LdstImmpost(Ldr32LdstImmpost { wt: t, xn, simm }),
            Inst::Ldrb32LdstImmpre(Ldrb32LdstImmpre { wt: t, xn, simm }),
            Inst::Ldrb32LdstImmpost(Ldrb32LdstImmpost { wt: t, xn, simm }),
            Inst::Ldrh32LdstImmpre(Ldrh32LdstImmpre { wt: t, xn, simm }),
            Inst::Ldrh32LdstImmpost(Ldrh32LdstImmpost { wt: t, xn, simm }),
            Inst::Ldrsb64LdstImmpre(Ldrsb64LdstImmpre { xt: t, xn, simm }),
            Inst::Ldrsb64LdstImmpost(Ldrsb64LdstImmpost { xt: t, xn, simm }),
            Inst::Ldrsb32LdstImmpre(Ldrsb32LdstImmpre { wt: t, xn, simm }),
            Inst::Ldrsb32LdstImmpost(Ldrsb32LdstImmpost { wt: t, xn, simm }),
            Inst::Ldrsh64LdstImmpre(Ldrsh64LdstImmpre { xt: t, xn, simm }),
            Inst::Ldrsh64LdstImmpost(Ldrsh64LdstImmpost { xt: t, xn, simm }),
            Inst::Ldrsh32LdstImmpre(Ldrsh32LdstImmpre { wt: t, xn, simm }),
            Inst::Ldrsh32LdstImmpost(Ldrsh32LdstImmpost { wt: t, xn, simm }),
            Inst::Ldrsw64LdstImmpre(Ldrsw64LdstImmpre { xt: t, xn, simm }),
            Inst::Ldrsw64LdstImmpost(Ldrsw64LdstImmpost { xt: t, xn, simm }),
            Inst::Str64LdstImmpre(Str64LdstImmpre { xt: t, xn, simm }),
            Inst::Str64LdstImmpost(Str64LdstImmpost { xt: t, xn, simm }),
            Inst::Str32LdstImmpre(Str32LdstImmpre { wt: t, xn, simm }),
            Inst::Str32LdstImmpost(Str32LdstImmpost { wt: t, xn, simm }),
            Inst::Strb32LdstImmpre(Strb32LdstImmpre { wt: t, xn, simm }),
            Inst::Strb32LdstImmpost(Strb32LdstImmpost { wt: t, xn, simm }),
            Inst::Strh32LdstImmpre(Strh32LdstImmpre { wt: t, xn, simm }),
            Inst::Strh32LdstImmpost(Strh32LdstImmpost { wt: t, xn, simm }),
        ]);
    }

    // Pre- and post-indexed 64-bit LDP and STP: Rt, Rt2, Rn and an offset, a
    // multiple of 8 from -512 to 504.
    for (t1, t2, n, imm) in [
        (29, 30, 31, -16),
        (1, 2, 3, -512),
        (1, 2, 3, 504),
        (31, 0, 31, 0),
    ] {
        let (xt1, xt2, xn) = (gpr(t1), gpr(t2), gpr_sp(n));
        let imm = SignedI16InU8::new(imm).expect("offset in range");
        cases.extend([
            Inst::Ldp64LdstpairPre(Ldp64LdstpairPre { xt1, xt2, xn, imm }),
            Inst::Ldp64LdstpairPost(Ldp64LdstpairPost { xt1, xt2, xn, imm }),
            Inst::Stp64LdstpairPre(Stp64LdstpairPre { xt1, xt2, xn, imm }),
            Inst::Stp64LdstpairPost(Stp64LdstpairPost { xt1, xt2, xn, imm }),
        ]);
    }

    // Pre- and post-indexed 32-bit LDP and STP, and LDPSW: Rt, Rt2, Rn and an
    // offset, a multiple of 4 from -256 to 252.
    for (t1, t2, n, imm) in [(1, 2, 31, -256), (1, 2, 3, 252), (31, 0, 4, 4)] {
        let (t1, t2, xn) = (gpr(t1), gpr(t2), gpr_sp(n));
        let imm = SignedI16InU8::new(imm).expect("offset in range");
        cases.extend([
            Inst::Ldp32LdstpairPre(Ldp32LdstpairPre {
                wt1: t1,
                wt2: t2,
                xn,
                imm,
            }),
            Inst::Ldp32LdstpairPost(Ldp32LdstpairPost {
                wt1: t1,
                wt2: t2,
                xn,
                imm,
            }),
            Inst::Stp32LdstpairPre(Stp32LdstpairPre {
                wt1: t1,
                wt2: t2,
                xn,
                imm,
            }),
            Inst::Stp32LdstpairPost(Stp32LdstpairPost {
                wt1: t1,
                wt2: t2,
                xn,
                imm,
            }),
            Inst::Ldpsw64LdstpairPre(Ldpsw64LdstpairPre {
                xt1: t1,
                xt2: t2,
                xn,
                imm,
            }),
            Inst::Ldpsw64LdstpairPost(Ldpsw64LdstpairPost {
                xt1: t1,
                xt2: t2,
                xn,
                imm,
            }),
        ]);
    }
    cases
}

fn register_offset_cases() -> Vec<Inst> {
    let mut cases = Vec::new();

    // Each extension and amount, at Rt, Rn and Rm of 0 and 31.
    for (t, n, m) in [(0, 31, 0), (31, 0, 31)] {
        let (rt, xn, m) = (gpr(t), gpr_sp(n), gpr(m));
        for extend in IndexExtend::ALL {
            // Halfword accesses: LDRH, LDRSH and STRH.
            for amount in IndexAmount1::ALL {
                cases.extend([
                    Inst::Ldrh32LdstRegoff(Ldrh32LdstRegoff {
                        wt: rt,
                        xn,
                        m,
                        extend,
                        amount,
                    }),
                    Inst::Ldrsh32LdstRegoff(Ldrsh32LdstRegoff {
                        wt: rt,
                        xn,
                        m,
                        extend,
                        amount,
                    }),
                    Inst::Ldrsh64LdstRegoff(Ldrsh64LdstRegoff {
                        xt: rt,
                        xn,
                        m,
                        extend,
                        amount,
                    }),
                    Inst::Strh32LdstRegoff(Strh32LdstRegoff {
                        wt: rt,
                        xn,
                        m,
                        extend,
                        amount,
                    }),
                ]);
            }

            // Word accesses: 32-bit LDR and STR, and LDRSW.
            for amount in IndexAmount2::ALL {
                cases.extend([
                    Inst::Ldr32LdstRegoff(Ldr32LdstRegoff {
                        wt: rt,
                        xn,
                        m,
                        extend,
                        amount,
                    }),
                    Inst::Ldrsw64LdstRegoff(Ldrsw64LdstRegoff {
                        xt: rt,
                        xn,
                        m,
                        extend,
                        amount,
                    }),
                    Inst::Str32LdstRegoff(Str32LdstRegoff {
                        wt: rt,
                        xn,
                        m,
                        extend,
                        amount,
                    }),
                ]);
            }

            // Doubleword accesses: 64-bit LDR and STR.
            for amount in IndexAmount3::ALL {
                cases.extend([
                    Inst::Ldr64LdstRegoff(Ldr64LdstRegoff {
                        xt: rt,
                        xn,
                        m,
                        extend,
                        amount,
                    }),
                    Inst::Str64LdstRegoff(Str64LdstRegoff {
                        xt: rt,
                        xn,
                        m,
                        extend,
                        amount,
                    }),
                ]);
            }
        }
    }
    cases
}

fn prefetch_cases() -> Vec<Inst> {
    let mut cases = Vec::new();

    // Every operation on the unsigned-offset form, at Rn of 31 and the largest
    // offset.
    for prfop in PrefetchOpIr::ALL {
        // LLVM 22 has no `ir` operation, which Arm's table gives the
        // unsigned-offset form. It is expected in LLVM 23.
        if prfop != PrefetchOpIr::Ir {
            cases.push(Inst::PrfmPLdstPos(PrfmPLdstPos {
                prfop,
                xn: gpr_sp(31),
                pimm: ScaledU16InU16::new(32760).expect("offset in range"),
            }));
        }
    }

    // Every operation on the unscaled and literal forms, at Rn of 0 and the
    // most negative offsets.
    for prfop in PrefetchOp::ALL {
        cases.extend([
            Inst::PrfumPLdstUnscaled(PrfumPLdstUnscaled {
                prfop,
                xn: gpr_sp(0),
                simm: SignedI16InU16::new(-256).expect("offset in range"),
            }),
            Inst::PrfmPLoadlit(PrfmPLoadlit {
                prfop,
                label: SignedI32InU32::new(-1048576).expect("offset in range"),
            }),
        ]);
    }
    cases
}

fn reserved_cases() -> Vec<Inst> {
    vec![
        Inst::UdfOnlyPermUndef(UdfOnlyPermUndef {
            imm: b16::new(0).expect("imm16 in range"),
        }),
        Inst::UdfOnlyPermUndef(UdfOnlyPermUndef {
            imm: b16::new(0xffff).expect("imm16 in range"),
        }),
    ]
}

fn extasm_llvm_path() -> PathBuf {
    std::env::var_os("BIASM_EXTASM_LLVM_PATH")
        .expect("BIASM_EXTASM_LLVM_PATH is not set")
        .into()
}

#[test]
fn diff_llvm() {
    let llvm = Llvm::new(extasm_llvm_path(), Target::Aarch64);
    for inst in diff_cases() {
        let our_bits = inst.encode().unwrap();
        let text = assembly_text(inst);
        let llvm_bytes = llvm.assemble(&text).unwrap();
        assert_eq!(
            llvm_bytes,
            our_bits.to_le_bytes(),
            "us and LLVM disagree for {text}"
        );
    }
}
