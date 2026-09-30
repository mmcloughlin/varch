use aarch64_asm::Inst;
use aarch64_asm::types::{
    Add64AddsubExt, Add64AddsubImm, Add64AddsubShift, AddAddsubExtOp, AddAddsubImmOp,
    AddAddsubShiftOp, Adds64AddsubShift, AddsAddsubShiftOp, And32LogImm, And32LogShift,
    And64LogImm, AndLogShiftOp, Csel64Condsel, CselOp, Gpr, GprSp, Ldp64LdstpairOff, Ldr64LdstPos,
    Ldrb32LdstPos, Ldur64LdstUnscaled, LogicalImmediate32, LogicalImmediate64, Madd64aDp3src,
    StxrSr64Ldstexclr, Umulh64Dp3src,
};
use prim::{ScaledU16InU16, SignedI16InU8, SignedI16InU16, U8Max, U16Max};

/// A general-purpose register operand from a raw index.
fn gpr(index: u8) -> Gpr {
    Gpr {
        index: U8Max::new(index).expect("register index in range"),
    }
}

/// A stack-or-general register operand from a raw index.
fn gpr_sp(index: u8) -> GprSp {
    GprSp {
        index: U8Max::new(index).expect("register index in range"),
    }
}

#[test]
fn add_64_addsub_shift() {
    // ADD X1, X2, X3, LSR #1
    let inst = Inst::Add64AddsubShift(Add64AddsubShift {
        xd: gpr(1),
        xn: gpr(2),
        xm: gpr(3),
        shift: AddAddsubShiftOp::Lsr,
        amount: U8Max::new(1).expect("amount in range"),
    });
    let bits = 0x8b430441u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn adds_64_addsub_shift() {
    // ADDS X1, X2, X3, LSR #1
    let inst = Inst::Adds64AddsubShift(Adds64AddsubShift {
        xd: gpr(1),
        xn: gpr(2),
        xm: gpr(3),
        shift: AddsAddsubShiftOp::Lsr,
        amount: U8Max::new(1).expect("amount in range"),
    });
    let bits = 0xab430441u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn and_32_log_shift() {
    // AND W1, W2, W3, LSR #1
    let inst = Inst::And32LogShift(And32LogShift {
        wd: gpr(1),
        wn: gpr(2),
        wm: gpr(3),
        shift: AndLogShiftOp::Lsr,
        amount: U8Max::new(1).expect("in range"),
    });
    let bits = 0x0a430441u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn add_64_addsub_imm() {
    // ADD X1, X2, #0xabc, LSL #12
    let inst = Inst::Add64AddsubImm(Add64AddsubImm {
        xd: gpr_sp(1),
        xn: gpr_sp(2),
        imm: U16Max::new(0xabc).expect("imm12 in range"),
        shift: AddAddsubImmOp::Lsl12,
    });
    let bits = 0x916af041u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn and_64_log_imm() {
    // AND X1, X2, #0xff
    let inst = Inst::And64LogImm(And64LogImm {
        xd: gpr_sp(1),
        xn: gpr(2),
        imm: LogicalImmediate64::from_u64(0xff).expect("valid logical immediate"),
    });
    let bits = 0x92401c41u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn and_32_log_imm() {
    // AND W1, W2, #0xff
    let inst = Inst::And32LogImm(And32LogImm {
        wd: gpr_sp(1),
        wn: gpr(2),
        imm: LogicalImmediate32::from_u32(0xff).expect("valid logical immediate"),
    });
    let bits = 0x12001c41u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn add_64_addsub_ext() {
    // ADD X1, X2, W3, UXTW #2
    let inst = Inst::Add64AddsubExt(Add64AddsubExt {
        xd: gpr_sp(1),
        xn: gpr_sp(2),
        m: gpr(3),
        extend: AddAddsubExtOp::Uxtw,
        amount: U8Max::new(2).expect("in range"),
    });
    let bits = 0x8b234841u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn umulh_64_dp_3src() {
    // UMULH X3, X5, X7
    let inst = Inst::Umulh64Dp3src(Umulh64Dp3src {
        xd: gpr(3),
        xn: gpr(5),
        xm: gpr(7),
    });
    let bits = 0x9bc77ca3u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn umulh_64_dp_3src_zr() {
    // UMULH XZR, XZR, XZR
    let inst = Inst::Umulh64Dp3src(Umulh64Dp3src {
        xd: gpr(31),
        xn: gpr(31),
        xm: gpr(31),
    });
    let bits = 0x9bdf7fffu32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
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
    // MADD X1, X2, X3, X4
    let inst = Inst::Madd64aDp3src(Madd64aDp3src {
        xd: gpr(1),
        xn: gpr(2),
        xm: gpr(3),
        xa: gpr(4),
    });
    let bits = 0x9b031041u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn madd_64a_dp_3src_zr() {
    // MADD XZR, XZR, XZR, XZR
    let inst = Inst::Madd64aDp3src(Madd64aDp3src {
        xd: gpr(31),
        xn: gpr(31),
        xm: gpr(31),
        xa: gpr(31),
    });
    let bits = 0x9b1f7fffu32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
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
    // CSEL X1, X2, X3, EQ
    let inst = Inst::Csel64Condsel(Csel64Condsel {
        xd: gpr(1),
        xn: gpr(2),
        xm: gpr(3),
        cond: CselOp::Eq,
    });
    let bits = 0x9a830041u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn csel_64_condsel_zr() {
    // CSEL XZR, XZR, XZR, NV
    let inst = Inst::Csel64Condsel(Csel64Condsel {
        xd: gpr(31),
        xn: gpr(31),
        xm: gpr(31),
        cond: CselOp::Nv,
    });
    let bits = 0x9a9ff3ffu32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn csel_64_condsel_conditions() {
    // The condition table is dense and in order, so a variant's position
    // in `ALL` is the pattern that encodes it, and every pattern decodes.
    for (index, cond) in CselOp::ALL.into_iter().enumerate() {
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
fn ldr_64_ldst_pos() {
    // LDR X1, [X2, #16]
    let inst = Inst::Ldr64LdstPos(Ldr64LdstPos {
        xt: gpr(1),
        xn: gpr_sp(2),
        pimm: ScaledU16InU16::new(16).expect("offset in range"),
    });
    let bits = 0xf9400841u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn ldrb_32_ldst_pos() {
    // LDRB W1, [X2, #16]
    let inst = Inst::Ldrb32LdstPos(Ldrb32LdstPos {
        wt: gpr(1),
        xn: gpr_sp(2),
        pimm: U16Max::new(16).expect("offset in range"),
    });
    let bits = 0x39404041u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn ldur_64_ldst_unscaled() {
    // LDUR X1, [X2, #-8]
    let inst = Inst::Ldur64LdstUnscaled(Ldur64LdstUnscaled {
        xt: gpr(1),
        xn: gpr_sp(2),
        simm: SignedI16InU16::new(-8).expect("offset in range"),
    });
    let bits = 0xf85f8041u32;
    assert_eq!(inst.encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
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
fn admits_register_overlap() {
    // These instructions trigger "CONSTRAINED UNPREDICTABLE" behavior in the
    // architecture due to register overlaps. Toolchains differ on how to handle
    // these cases: for example, GNU `as` assembles them with a warning, while
    // `llvm-mc` refuses them. Our policy considers these valid encodings, and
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
        extend: AddAddsubExtOp::Uxtw,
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
        shift: AndLogShiftOp::Lsr,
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
