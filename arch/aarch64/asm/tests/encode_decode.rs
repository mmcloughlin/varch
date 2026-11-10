use aarch64_asm::Inst;
use aarch64_asm::imm::{LogicalImmediate32, LogicalImmediate64};
use aarch64_asm::types::{
    AcrossLanesArrangement, Add64AddsubExt, Add64AddsubImm, Add64AddsubShift, Adds64AddsubShift,
    AddsubShift, AddvAsimdallOnly, AdrOnlyPcreladdr, AdrpOnlyPcreladdr, And32LogImm, And32LogShift,
    And64LogImm, BOnlyBranchImm, BOnlyCondbranch, Bfm32mBitfield, Bfm64mBitfield, ByteArrangement,
    ByteIndexExtend, Ccmp64CondcmpImm, CntAsimdmiscR, Cond, Csel64Condsel, ElementBhs, Extend,
    Extr32Extract, Extr64Extract, ImmShift, IndexAmount0, IndexAmount3, IndexExtend,
    Ldp64LdstpairOff, Ldp64LdstpairPost, Ldr64LdstImmpost, Ldr64LdstImmpre, Ldr64LdstPos,
    Ldr64LdstRegoff, Ldrb32LdstPos, Ldrb32bLdstRegoff, Ldrb32blLdstRegoff, Ldur64LdstUnscaled,
    Madd64aDp3src, Movk32Movewide, Movk64Movewide, PrefetchOpIr, PrefetchOpNamed, PrfmPLdstPos,
    PrfmPLdstRegoff, Shift, Stp64LdstpairPre, StpDLdstpairPre, Str64LdstImmpre, StxrSr64Ldstexclr,
    TbnzOnlyTestbranch, TbzOnlyTestbranch, UdfOnlyPermUndef, UmovAsimdinsWW, Umulh64Dp3src,
};
use prim::{
    BaseType, ScaledU8InU8, ScaledU16InU16, SignedI16InU8, SignedI16InU16, SignedI32InU32,
    SignedI64InU32, U8Max, U16Max, b4, b5, b6, b16,
};

mod common;

use common::{assembly_text, gpr, gpr_sp, simd_fp};

#[test]
fn add_64_addsub_shift() {
    let inst = Inst::Add64AddsubShift(Add64AddsubShift {
        xd: gpr(1),
        xn: gpr(2),
        xm: gpr(3),
        shift: AddsubShift::Lsr,
        amount: U8Max::new(1).expect("amount in range"),
    });
    let bits = 0x8b430441u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "add x1, x2, x3, lsr #1");
}

#[test]
fn adds_64_addsub_shift() {
    let inst = Inst::Adds64AddsubShift(Adds64AddsubShift {
        xd: gpr(1),
        xn: gpr(2),
        xm: gpr(3),
        shift: AddsubShift::Lsr,
        amount: U8Max::new(1).expect("amount in range"),
    });
    let bits = 0xab430441u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "adds x1, x2, x3, lsr #1");
}

#[test]
fn and_32_log_shift() {
    let inst = Inst::And32LogShift(And32LogShift {
        wd: gpr(1),
        wn: gpr(2),
        wm: gpr(3),
        shift: Shift::Lsr,
        amount: U8Max::new(1).expect("in range"),
    });
    let bits = 0x0a430441u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "and w1, w2, w3, lsr #1");
}

#[test]
fn add_64_addsub_imm() {
    let inst = Inst::Add64AddsubImm(Add64AddsubImm {
        xd: gpr_sp(1),
        xn: gpr_sp(2),
        imm: U16Max::new(0xabc).expect("imm12 in range"),
        shift: ImmShift::Lsl12,
    });
    let bits = 0x916af041u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "add x1, x2, #2748, lsl #12");
}

#[test]
fn and_64_log_imm() {
    let inst = Inst::And64LogImm(And64LogImm {
        xd: gpr_sp(1),
        xn: gpr(2),
        imm: LogicalImmediate64::from_u64(0xff).expect("valid logical immediate"),
    });
    let bits = 0x92401c41u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "and x1, x2, #0xff");
}

#[test]
fn and_64_log_imm_undefined() {
    // Each `N` and `imms` the decode makes UNDEFINED, at `immr` 0 and 63, in
    // `and x0, x23, #imm`.
    for (n, imms) in [
        (1, 0b111111),
        (0, 0b111111),
        (0, 0b111110),
        (0, 0b011111),
        (0, 0b101111),
        (0, 0b110111),
        (0, 0b111011),
        (0, 0b111101),
    ] {
        for immr in [0, 63] {
            let bits = 0x9200_02e0 | (n << 22) | (immr << 16) | (imms << 10);
            assert_eq!(Inst::decode(bits), None, "{bits:#010x}");
        }
    }
}

#[test]
fn and_64_log_imm_element_sizes() {
    // At each element size, the largest `imms` the decode defines: all but
    // the top bit of each element set.
    for (n, imms, mask) in [
        (1, 0b111110, 0x7fff_ffff_ffff_ffffu64),
        (0, 0b011110, 0x7fff_ffff_7fff_ffff),
        (0, 0b101110, 0x7fff_7fff_7fff_7fff),
        (0, 0b110110, 0x7f7f_7f7f_7f7f_7f7f),
        (0, 0b111010, 0x7777_7777_7777_7777),
        (0, 0b111100, 0x5555_5555_5555_5555),
    ] {
        let bits = 0x9200_02e0 | (n << 22) | (imms << 10);
        assert_eq!(Inst::decode(bits).and_then(Inst::encode), Some(bits));
        assert_eq!(
            Inst::decode(bits).map(assembly_text),
            Some(format!("and x0, x23, #{mask:#x}")),
        );
    }
}

#[test]
fn and_64_log_imm_redundant() {
    // In a 16-bit element, `immr` 011100 gives the same bitmask as 001100.
    // The word keeps its own `immr`.
    let bits = 0x921cb6e0;
    assert_eq!(Inst::decode(bits).and_then(Inst::encode), Some(bits));
    assert_eq!(
        Inst::decode(bits).map(assembly_text).as_deref(),
        Some("and x0, x23, #0xfff3fff3fff3fff3"),
    );
    assert_eq!(
        Inst::decode(0x920cb6e0).map(assembly_text).as_deref(),
        Some("and x0, x23, #0xfff3fff3fff3fff3"),
    );
}

#[test]
fn and_32_log_imm() {
    let inst = Inst::And32LogImm(And32LogImm {
        wd: gpr_sp(1),
        wn: gpr(2),
        imm: LogicalImmediate32::from_u32(0xff).expect("valid logical immediate"),
    });
    let bits = 0x12001c41u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "and w1, w2, #0xff");
}

#[test]
fn and_32_log_imm_undefined() {
    // Each `imms` the decode makes UNDEFINED with `N` zero, at `immr` 0 and
    // 63, in `and w0, w23, #imm`.
    for imms in [
        0b111111, 0b111110, 0b011111, 0b101111, 0b110111, 0b111011, 0b111101,
    ] {
        for immr in [0, 63] {
            let bits = 0x1200_02e0 | (immr << 16) | (imms << 10);
            assert_eq!(Inst::decode(bits), None, "{bits:#010x}");
        }
    }
}

#[test]
fn and_32_log_imm_wsp() {
    let inst = Inst::And32LogImm(And32LogImm {
        wd: gpr_sp(31),
        wn: gpr(31),
        imm: LogicalImmediate32::from_u32(0xff).expect("valid logical immediate"),
    });
    let bits = 0x12001fffu32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "and wsp, wzr, #0xff");
}

#[test]
fn add_64_addsub_ext() {
    let inst = Inst::Add64AddsubExt(Add64AddsubExt {
        xd: gpr_sp(1),
        xn: gpr_sp(2),
        m: gpr(3),
        extend: Extend::Uxtw,
        amount: U8Max::new(2).expect("in range"),
    });
    let bits = 0x8b234841u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "add x1, x2, w3, uxtw #2");
}

#[test]
fn add_64_addsub_ext_sp() {
    let inst = Inst::Add64AddsubExt(Add64AddsubExt {
        xd: gpr_sp(31),
        xn: gpr_sp(2),
        m: gpr(31),
        extend: Extend::Uxtx,
        amount: U8Max::new(3).expect("in range"),
    });
    let bits = 0x8b3f6c5fu32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "add sp, x2, xzr, uxtx #3");
}

#[test]
fn umulh_64_dp_3src() {
    let inst = Inst::Umulh64Dp3src(Umulh64Dp3src {
        xd: gpr(3),
        xn: gpr(5),
        xm: gpr(7),
    });
    let bits = 0x9bc77ca3u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "umulh x3, x5, x7");
}

#[test]
fn umulh_64_dp_3src_zr() {
    let inst = Inst::Umulh64Dp3src(Umulh64Dp3src {
        xd: gpr(31),
        xn: gpr(31),
        xm: gpr(31),
    });
    let bits = 0x9bdf7fffu32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "umulh xzr, xzr, xzr");
}

#[test]
fn umulh_64_dp_3src_should_be_tolerance() {
    // Ra (14:10) is should-be-one: any Ra decodes; encode emits 0b11111.
    let umulh = Inst::Umulh64Dp3src(Umulh64Dp3src {
        xd: gpr(0),
        xn: gpr(0),
        xm: gpr(0),
    });
    let canonical = 0x9bc07c00u32;
    for word in [0x9bc00000u32, 0x9bc02800u32, canonical] {
        assert_eq!(Inst::decode(word), Some(umulh), "word = {word:#010x}");
        let inst = Inst::decode(word).expect("decodes to umulh");
        assert_eq!(inst.encode(), Some(canonical), "word = {word:#010x}");
    }
}

#[test]
fn madd_64a_dp_3src() {
    let inst = Inst::Madd64aDp3src(Madd64aDp3src {
        xd: gpr(1),
        xn: gpr(2),
        xm: gpr(3),
        xa: gpr(4),
    });
    let bits = 0x9b031041u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "madd x1, x2, x3, x4");
}

#[test]
fn madd_64a_dp_3src_zr() {
    let inst = Inst::Madd64aDp3src(Madd64aDp3src {
        xd: gpr(31),
        xn: gpr(31),
        xm: gpr(31),
        xa: gpr(31),
    });
    let bits = 0x9b1f7fffu32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "madd xzr, xzr, xzr, xzr");
}

#[test]
fn madd_64a_dp_3src_distinct_from_umulh() {
    // Both sit in dp_3src with Ra live for one and should-be for the
    // other, so the decode tree has to keep them apart on op31 alone.
    let madd = Inst::Madd64aDp3src(Madd64aDp3src {
        xd: gpr(0),
        xn: gpr(0),
        xm: gpr(0),
        xa: gpr(31),
    });
    let bits = 0x9b007c00u32;
    assert_eq!(madd.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(madd));
}

#[test]
fn csel_64_condsel() {
    let inst = Inst::Csel64Condsel(Csel64Condsel {
        xd: gpr(1),
        xn: gpr(2),
        xm: gpr(3),
        cond: Cond::Eq,
    });
    let bits = 0x9a830041u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "csel x1, x2, x3, eq");
}

#[test]
fn csel_64_condsel_zr() {
    let inst = Inst::Csel64Condsel(Csel64Condsel {
        xd: gpr(31),
        xn: gpr(31),
        xm: gpr(31),
        cond: Cond::Nv,
    });
    let bits = 0x9a9ff3ffu32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "csel xzr, xzr, xzr, nv");
}

#[test]
fn csel_64_condsel_conditions() {
    // The condition table is dense and in order, so a variant's position
    // in `ALL` is the pattern that encodes it, and every pattern decodes.
    for (index, cond) in Cond::ALL.into_iter().enumerate() {
        let value = u32::try_from(index).expect("condition index in range");
        let inst = Inst::Csel64Condsel(Csel64Condsel {
            xd: gpr(1),
            xn: gpr(2),
            xm: gpr(3),
            cond,
        });
        let bits = 0x9a830041u32 | (value << 12);
        assert_eq!(inst.encode(), Some(bits), "cond = {value}");
        assert_eq!(Inst::decode(bits), Some(inst), "cond = {value}");
    }
}

#[test]
fn ccmp_64_condcmp_imm() {
    let inst = Inst::Ccmp64CondcmpImm(Ccmp64CondcmpImm {
        xn: gpr(1),
        imm: b5::new(2).expect("imm in range"),
        nzcv: b4::new(4).expect("nzcv in range"),
        cond: Cond::Ne,
    });
    let bits = 0xfa421824u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "ccmp x1, #2, #4, ne");

    // The same word with o3, then o2, set, which the class leaves
    // unallocated.
    assert_eq!(Inst::decode(0xfa421834), None);
    assert_eq!(Inst::decode(0xfa421c24), None);
}

#[test]
fn movk_64_movewide() {
    let inst = Inst::Movk64Movewide(Movk64Movewide {
        xd: gpr(1),
        imm: b16::new(0x1234).expect("imm16 in range"),
        shift: ScaledU8InU8::new(16).expect("shift in range"),
    });
    let bits = 0xf2a24681u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "movk x1, #4660, lsl #16");
}

#[test]
fn movk_32_movewide() {
    let inst = Inst::Movk32Movewide(Movk32Movewide {
        wd: gpr(1),
        imm: b16::new(0x1234).expect("imm16 in range"),
        shift: ScaledU8InU8::new(16).expect("shift in range"),
    });
    let bits = 0x72a24681u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "movk w1, #4660, lsl #16");

    // The same word with hw at 10 and 11, whose top bit the 32-bit form fixes at 0.
    assert_eq!(Inst::decode(0x72c24681), None);
    assert_eq!(Inst::decode(0x72e24681), None);
}

#[test]
fn extr_64_extract() {
    let inst = Inst::Extr64Extract(Extr64Extract {
        xd: gpr(1),
        xn: gpr(2),
        xm: gpr(3),
        lsb: b6::new(4).expect("lsb in range"),
    });
    let bits = 0x93c31041u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "extr x1, x2, x3, #4");

    // The same word with op0 (bits 30:29) at 11, which the extract class excludes.
    assert_eq!(Inst::decode(0xf3c31041), None);
}

#[test]
fn extr_32_extract() {
    let inst = Inst::Extr32Extract(Extr32Extract {
        wd: gpr(1),
        wn: gpr(2),
        wm: gpr(3),
        lsb: b5::new(4).expect("lsb in range"),
    });
    let bits = 0x13831041u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "extr w1, w2, w3, #4");

    // The same word with imms at 100100, whose top bit the 32-bit form fixes at 0.
    assert_eq!(Inst::decode(0x13839041), None);
}

#[test]
fn bfm_64m_bitfield() {
    let inst = Inst::Bfm64mBitfield(Bfm64mBitfield {
        xd: gpr(1),
        xn: gpr(2),
        immr: b6::new(3).expect("immr in range"),
        imms: b6::new(4).expect("imms in range"),
    });
    let bits = 0xb3431041u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "bfm x1, x2, #3, #4");

    // The same word with N at 0, which the 64-bit form fixes at 1.
    assert_eq!(Inst::decode(0xb3031041), None);
}

#[test]
fn bfm_32m_bitfield() {
    let inst = Inst::Bfm32mBitfield(Bfm32mBitfield {
        wd: gpr(1),
        wn: gpr(2),
        immr: b5::new(3).expect("immr in range"),
        imms: b5::new(4).expect("imms in range"),
    });
    let bits = 0x33031041u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "bfm w1, w2, #3, #4");

    // The same word with immr at 100011, then imms at 100100, whose top bits
    // the 32-bit form leaves undefined.
    assert_eq!(Inst::decode(0x33231041), None);
    assert_eq!(Inst::decode(0x33039041), None);
}

#[test]
fn b_only_branch_imm() {
    let inst = Inst::BOnlyBranchImm(BOnlyBranchImm {
        label: SignedI32InU32::new(-8).expect("offset in range"),
    });
    let bits = 0x17fffffeu32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "b -8");
}

#[test]
fn b_only_condbranch() {
    let inst = Inst::BOnlyCondbranch(BOnlyCondbranch {
        cond: Cond::Ne,
        label: SignedI32InU32::new(-8).expect("offset in range"),
    });
    let bits = 0x54ffffc1u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "b.ne -8");
}

#[test]
fn adr_only_pcreladdr() {
    let inst = Inst::AdrOnlyPcreladdr(AdrOnlyPcreladdr {
        xd: gpr(1),
        label: SignedI32InU32::new(5).expect("offset in range"),
    });
    let bits = 0x30000021u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "adr x1, 5");
}

#[test]
fn adrp_only_pcreladdr() {
    let inst = Inst::AdrpOnlyPcreladdr(AdrpOnlyPcreladdr {
        xd: gpr(1),
        label: SignedI64InU32::new(20480).expect("offset in range"),
    });
    let bits = 0xb0000021u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "adrp x1, 20480");
}

#[test]
fn tbz_only_testbranch() {
    let inst = Inst::TbzOnlyTestbranch(TbzOnlyTestbranch {
        t: gpr(1),
        imm: b6::new(3).expect("bit number in range"),
        label: SignedI16InU16::new(8).expect("offset in range"),
    });
    let bits = 0x36180041u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "tbz w1, #3, 8");
}

#[test]
fn tbnz_only_testbranch() {
    let inst = Inst::TbnzOnlyTestbranch(TbnzOnlyTestbranch {
        t: gpr(1),
        imm: b6::new(35).expect("bit number in range"),
        label: SignedI16InU16::new(-8).expect("offset in range"),
    });
    let bits = 0xb71fffc1u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "tbnz x1, #35, -8");
}

#[test]
fn decode_rejects_bc_cond() {
    // Bit 4 set is BC.cond, which is out of scope: it requires FEAT_HBC.
    assert_eq!(Inst::decode(0x54ffffd1), None);
}

#[test]
fn udf_only_perm_undef() {
    let inst = Inst::UdfOnlyPermUndef(UdfOnlyPermUndef {
        imm: b16::new(0x1234).expect("imm16 in range"),
    });
    let bits = 0x00001234u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "udf #4660");
}

#[test]
fn ldr_64_ldst_pos() {
    let inst = Inst::Ldr64LdstPos(Ldr64LdstPos {
        xt: gpr(1),
        xn: gpr_sp(2),
        pimm: ScaledU16InU16::new(16).expect("offset in range"),
    });
    let bits = 0xf9400841u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "ldr x1, [x2, #16]");
}

#[test]
fn ldrb_32_ldst_pos() {
    let inst = Inst::Ldrb32LdstPos(Ldrb32LdstPos {
        wt: gpr(1),
        xn: gpr_sp(2),
        pimm: U16Max::new(16).expect("offset in range"),
    });
    let bits = 0x39404041u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "ldrb w1, [x2, #16]");
}

#[test]
fn prfm_p_ldst_pos() {
    let inst = Inst::PrfmPLdstPos(PrfmPLdstPos {
        prfop: PrefetchOpIr::Ir,
        xn: gpr_sp(31),
        pimm: ScaledU16InU16::new(8).expect("offset in range"),
    });
    let bits = 0xf98007f8u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "prfm ir, [sp, #8]");
}

#[test]
fn ldr_64_ldst_regoff() {
    let inst = Inst::Ldr64LdstRegoff(Ldr64LdstRegoff {
        xt: gpr(1),
        xn: gpr_sp(2),
        m: gpr(3),
        extend: IndexExtend::Sxtw,
        amount: IndexAmount3::Amount3,
    });
    let bits = 0xf863d841u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "ldr x1, [x2, w3, sxtw #3]");

    // The same word with option at 000, which the decode makes UNDEFINED.
    assert_eq!(Inst::decode(0xf8631841), None);
}

#[test]
fn ldrb_32bl_ldst_regoff() {
    let inst = Inst::Ldrb32blLdstRegoff(Ldrb32blLdstRegoff {
        wt: gpr(1),
        xn: gpr_sp(2),
        xm: gpr(3),
        amount: IndexAmount0::Absent,
    });
    let bits = 0x38636841u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "ldrb w1, [x2, x3]");

    // The same word with `S` set, which writes the amount.
    let inst = Inst::Ldrb32blLdstRegoff(Ldrb32blLdstRegoff {
        wt: gpr(1),
        xn: gpr_sp(2),
        xm: gpr(3),
        amount: IndexAmount0::Amount0,
    });
    let bits = 0x38637841u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "ldrb w1, [x2, x3, lsl #0]");
}

#[test]
fn ldrb_32b_ldst_regoff() {
    let inst = Inst::Ldrb32bLdstRegoff(Ldrb32bLdstRegoff {
        wt: gpr(1),
        xn: gpr_sp(2),
        m: gpr(3),
        extend: ByteIndexExtend::Sxtw,
        amount: IndexAmount0::Absent,
    });
    let bits = 0x3863c841u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "ldrb w1, [x2, w3, sxtw]");

    // The same word with `S` set, which writes the amount.
    let inst = Inst::Ldrb32bLdstRegoff(Ldrb32bLdstRegoff {
        wt: gpr(1),
        xn: gpr_sp(2),
        m: gpr(3),
        extend: ByteIndexExtend::Sxtw,
        amount: IndexAmount0::Amount0,
    });
    let bits = 0x3863d841u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "ldrb w1, [x2, w3, sxtw #0]");

    // `option` at `000`, which the decode makes UNDEFINED.
    assert_eq!(Inst::decode(0x38630841), None);
}

#[test]
fn prfm_p_ldst_regoff() {
    let inst = Inst::PrfmPLdstRegoff(PrfmPLdstRegoff {
        prfop: PrefetchOpNamed::Pstl3strm,
        xn: gpr_sp(0),
        m: gpr(2),
        extend: IndexExtend::Sxtw,
        amount: IndexAmount3::Amount3,
    });
    let bits = 0xf8a2d815u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "prfm pstl3strm, [x0, w2, sxtw #3]");

    // `Rt` excludes `11xxx` (owned by `RPRFM`) so `11000` decodes to nothing.
    assert_eq!(Inst::decode(0xf8a26818), None);
}

#[test]
fn ldur_64_ldst_unscaled() {
    let inst = Inst::Ldur64LdstUnscaled(Ldur64LdstUnscaled {
        xt: gpr(1),
        xn: gpr_sp(2),
        simm: SignedI16InU16::new(-8).expect("offset in range"),
    });
    let bits = 0xf85f8041u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "ldur x1, [x2, #-8]");
}

#[test]
fn ldr_64_ldst_immpre() {
    let inst = Inst::Ldr64LdstImmpre(Ldr64LdstImmpre {
        xt: gpr(1),
        xn: gpr_sp(2),
        simm: SignedI16InU16::new(-8).expect("offset in range"),
    });
    let bits = 0xf85f8c41u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "ldr x1, [x2, #-8]!");
}

#[test]
fn ldr_64_ldst_immpost() {
    let inst = Inst::Ldr64LdstImmpost(Ldr64LdstImmpost {
        xt: gpr(1),
        xn: gpr_sp(2),
        simm: SignedI16InU16::new(-8).expect("offset in range"),
    });
    let bits = 0xf85f8441u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "ldr x1, [x2], #-8");
}

#[test]
fn ldp_64_ldstpair_off() {
    // LDP X1, X2, [X3, #-512]
    let inst = Inst::Ldp64LdstpairOff(Ldp64LdstpairOff {
        xt1: gpr(1),
        xt2: gpr(2),
        xn: gpr_sp(3),
        imm: SignedI16InU8::new(-512).expect("offset in range"),
    });
    let bits = 0xa9600861u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn stp_64_ldstpair_pre() {
    let inst = Inst::Stp64LdstpairPre(Stp64LdstpairPre {
        xt1: gpr(29),
        xt2: gpr(30),
        xn: gpr_sp(31),
        imm: SignedI16InU8::new(-16).expect("offset in range"),
    });
    let bits = 0xa9bf7bfdu32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "stp x29, x30, [sp, #-16]!");
}

#[test]
fn ldp_64_ldstpair_post() {
    let inst = Inst::Ldp64LdstpairPost(Ldp64LdstpairPost {
        xt1: gpr(29),
        xt2: gpr(30),
        xn: gpr_sp(31),
        imm: SignedI16InU8::new(16).expect("offset in range"),
    });
    let bits = 0xa8c17bfdu32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "ldp x29, x30, [sp], #16");
}

#[test]
fn stp_d_ldstpair_pre() {
    let inst = Inst::StpDLdstpairPre(StpDLdstpairPre {
        dt1: simd_fp(8),
        dt2: simd_fp(9),
        xn: gpr_sp(31),
        imm: SignedI16InU8::new(-16).expect("offset in range"),
    });
    let bits = 0x6dbf27e8u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "stp d8, d9, [sp, #-16]!");
}

#[test]
fn cnt_asimdmisc_r() {
    let inst = Inst::CntAsimdmiscR(CntAsimdmiscR {
        vd: simd_fp(2),
        t: ByteArrangement::B8,
        vn: simd_fp(17),
    });
    let bits = 0x0e205a22u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "cnt v2.8b, v17.8b");

    // `size` outside `00` is reserved, so `01` decodes to nothing.
    assert_eq!(Inst::decode(0x0e605a22), None);
}

#[test]
fn addv_asimdall_only() {
    let inst = Inst::AddvAsimdallOnly(AddvAsimdallOnly {
        d: simd_fp(31),
        vn: simd_fp(1),
        t: AcrossLanesArrangement::B16,
    });
    let bits = 0x4e31b83fu32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "addv b31, v1.16b");

    // `size:Q` at `100` and `size` at `11` are reserved.
    assert_eq!(Inst::decode(0x0eb1b800), None);
    assert_eq!(Inst::decode(0x0ef1b800), None);
    assert_eq!(Inst::decode(0x4ef1b800), None);
}

#[test]
fn umov_asimdins_w_w() {
    let inst = Inst::UmovAsimdinsWW(UmovAsimdinsWW {
        wd: gpr(1),
        vn: simd_fp(2),
        ts: ElementBhs::S1,
    });
    let bits = 0x0e0c3c41u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
    assert_eq!(assembly_text(inst), "umov w1, v2.s[1]");

    // `imm5` at `xx000` is reserved: no element, or a doubleword in a 32-bit
    // move.
    assert_eq!(Inst::decode(0x0e003c00), None);
    assert_eq!(Inst::decode(0x0e083c00), None);
    assert_eq!(Inst::decode(0x0e103c00), None);
    assert_eq!(Inst::decode(0x0e183c00), None);
}

#[test]
fn admits_register_overlap() {
    // These instructions trigger "CONSTRAINED UNPREDICTABLE" behavior in the
    // architecture due to register overlaps. Toolchains differ on how to handle
    // these cases: for example, GNU `as` assembles them with a warning, while
    // LLVM rejects them. Our policy considers these valid encodings, and
    // unpredictable behavior is determined by their attached semantics. This
    // test checks that policy: each case with a register overlap round-trips.

    // LDP X1, X1, [X3] loads one register twice.
    let ldp = Inst::Ldp64LdstpairOff(Ldp64LdstpairOff {
        xt1: gpr(1),
        xt2: gpr(1),
        xn: gpr_sp(3),
        imm: SignedI16InU8::new(0).expect("offset in range"),
    });
    assert_eq!(ldp.encode(), Some(0xa9400461));
    assert_eq!(Inst::decode(0xa9400461), Some(ldp));

    // STXR W1, X1, [X3] writes its status over its data.
    let data = Inst::StxrSr64Ldstexclr(StxrSr64Ldstexclr {
        ws: gpr(1),
        xt: gpr(1),
        xn: gpr_sp(3),
    });
    assert_eq!(data.encode(), Some(0xc8017c61));
    assert_eq!(Inst::decode(0xc8017c61), Some(data));

    // STXR W1, X2, [X1] writes its status over its base.
    let base = Inst::StxrSr64Ldstexclr(StxrSr64Ldstexclr {
        ws: gpr(1),
        xt: gpr(2),
        xn: gpr_sp(1),
    });
    assert_eq!(base.encode(), Some(0xc8017c22));
    assert_eq!(Inst::decode(0xc8017c22), Some(base));

    // LDR X1, [X1, #8]! writes its base back over the register it loads.
    let load = Inst::Ldr64LdstImmpre(Ldr64LdstImmpre {
        xt: gpr(1),
        xn: gpr_sp(1),
        simm: SignedI16InU16::new(8).expect("offset in range"),
    });
    assert_eq!(load.encode(), Some(0xf8408c21));
    assert_eq!(Inst::decode(0xf8408c21), Some(load));

    // STR X1, [X1, #8]! stores the register it writes back as its base.
    let store = Inst::Str64LdstImmpre(Str64LdstImmpre {
        xt: gpr(1),
        xn: gpr_sp(1),
        simm: SignedI16InU16::new(8).expect("offset in range"),
    });
    assert_eq!(store.encode(), Some(0xf8008c21));
    assert_eq!(Inst::decode(0xf8008c21), Some(store));
}

#[test]
fn decode_rejects_out_of_range_immediate() {
    // imm3 and imm6 sit at lsb 10, so adding 1 << 10 to a max-valued
    // encoding bumps the field one past its architectural maximum.

    // ADD_64_addsub_ext: imm3 is 0 to 4; imm3 = 5 is UNDEFINED.
    let add = Inst::Add64AddsubExt(Add64AddsubExt {
        xd: gpr_sp(1),
        xn: gpr_sp(2),
        m: gpr(3),
        extend: Extend::Uxtw,
        amount: U8Max::new(4).expect("in range"),
    })
    .encode()
    .expect("amount 4 encodes");
    assert_eq!(Inst::decode(add + (1 << 10)), None, "imm3 = 5 is UNDEFINED");

    // AND_32_log_shift: imm6 is 0 to 31; imm6 = 32 is UNDEFINED.
    let and = Inst::And32LogShift(And32LogShift {
        wd: gpr(1),
        wn: gpr(2),
        wm: gpr(3),
        shift: Shift::Lsr,
        amount: U8Max::new(31).expect("in range"),
    })
    .encode()
    .expect("amount 31 encodes");
    assert_eq!(
        Inst::decode(and + (1 << 10)),
        None,
        "imm6 = 32 is UNDEFINED"
    );
}

#[test]
fn round_trip() {
    for bits in 0u32..=u32::MAX {
        if let Some(inst) = Inst::decode(bits) {
            // Re-encode canonicalizes should-be bits; assert it decodes back,
            // not exact word equality.
            let enc = inst.encode().expect("decoded instruction re-encodes");
            assert_eq!(Inst::decode(enc), Some(inst), "bits = {bits:#010x}");
        }
    }
}
