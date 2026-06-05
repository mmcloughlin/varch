use asm::Inst;
use asm::types::{
    Add64AddsubExt, Add64AddsubImm, Add64AddsubShift, AddAddsubExtOp, AddAddsubImmOp,
    AddAddsubShiftOp, Adds64AddsubShift, AddsAddsubShiftOp, And32LogImm, And32LogShift,
    And64LogImm, AndLogShiftOp, Gpr, GprSp, LogicalImmediate32, LogicalImmediate64, Umulh64Dp3src,
};

#[test]
fn add_64_addsub_shift() {
    // ADD X1, X2, X3, LSR #1
    let inst = Inst::Add64AddsubShift(Add64AddsubShift {
        xd: Gpr { index: 1 },
        xn: Gpr { index: 2 },
        xm: Gpr { index: 3 },
        shift: AddAddsubShiftOp::Lsr,
        amount: 1,
    });
    let bits = 0x8b430441u32;
    assert_eq!(inst.clone().encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn adds_64_addsub_shift() {
    // ADDS X1, X2, X3, LSR #1
    let inst = Inst::Adds64AddsubShift(Adds64AddsubShift {
        xd: Gpr { index: 1 },
        xn: Gpr { index: 2 },
        xm: Gpr { index: 3 },
        shift: AddsAddsubShiftOp::Lsr,
        amount: 1,
    });
    let bits = 0xab430441u32;
    assert_eq!(inst.clone().encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn and_32_log_shift() {
    // AND W1, W2, W3, LSR #1
    let inst = Inst::And32LogShift(And32LogShift {
        wd: Gpr { index: 1 },
        wn: Gpr { index: 2 },
        wm: Gpr { index: 3 },
        shift: AndLogShiftOp::Lsr,
        amount: 1,
    });
    let bits = 0x0a430441u32;
    assert_eq!(inst.clone().encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn add_64_addsub_imm() {
    // ADD X1, X2, #0xabc, LSL #12
    let inst = Inst::Add64AddsubImm(Add64AddsubImm {
        xd: GprSp { index: 1 },
        xn: GprSp { index: 2 },
        imm: 0xabc,
        shift: AddAddsubImmOp::Lsl12,
    });
    let bits = 0x916af041u32;
    assert_eq!(inst.clone().encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn and_64_log_imm() {
    // AND X1, X2, #0xff
    let inst = Inst::And64LogImm(And64LogImm {
        xd: GprSp { index: 1 },
        xn: Gpr { index: 2 },
        imm: LogicalImmediate64::from_u64(0xff).expect("valid logical immediate"),
    });
    let bits = 0x92401c41u32;
    assert_eq!(inst.clone().encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn and_32_log_imm() {
    // AND W1, W2, #0xff
    let inst = Inst::And32LogImm(And32LogImm {
        wd: GprSp { index: 1 },
        wn: Gpr { index: 2 },
        imm: LogicalImmediate32::from_u32(0xff).expect("valid logical immediate"),
    });
    let bits = 0x12001c41u32;
    assert_eq!(inst.clone().encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn add_64_addsub_ext() {
    // ADD X1, X2, W3, UXTW #2
    let inst = Inst::Add64AddsubExt(Add64AddsubExt {
        xd: GprSp { index: 1 },
        xn: GprSp { index: 2 },
        m: Gpr { index: 3 },
        extend: AddAddsubExtOp::Uxtw,
        amount: 2,
    });
    let bits = 0x8b234841u32;
    assert_eq!(inst.clone().encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn umulh_64_dp_3src() {
    // UMULH X3, X5, X7
    let inst = Inst::Umulh64Dp3src(Umulh64Dp3src {
        xd: Gpr { index: 3 },
        xn: Gpr { index: 5 },
        xm: Gpr { index: 7 },
    });
    let bits = 0x9bc77ca3u32;
    assert_eq!(inst.clone().encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn umulh_64_dp_3src_zr() {
    // UMULH XZR, XZR, XZR
    let inst = Inst::Umulh64Dp3src(Umulh64Dp3src {
        xd: Gpr { index: 31 },
        xn: Gpr { index: 31 },
        xm: Gpr { index: 31 },
    });
    let bits = 0x9bdf7fffu32;
    assert_eq!(inst.clone().encode(), Some(bits));
    assert_eq!(Inst::decode(bits), Some(inst));
}

#[test]
fn umulh_64_dp_3src_should_be_tolerance() {
    // Ra (14:10) is should-be-one: any Ra decodes; encode emits 0b11111.
    let umulh = Inst::Umulh64Dp3src(Umulh64Dp3src {
        xd: Gpr { index: 0 },
        xn: Gpr { index: 0 },
        xm: Gpr { index: 0 },
    });
    let canonical = 0x9bc07c00u32;
    for word in [0x9bc00000u32, 0x9bc02800u32, canonical] {
        assert_eq!(
            Inst::decode(word),
            Some(umulh.clone()),
            "word = {word:#010x}"
        );
        let inst = Inst::decode(word).expect("decodes to umulh");
        assert_eq!(inst.encode(), Some(canonical), "word = {word:#010x}");
    }
}

#[test]
fn round_trip() {
    for bits in 0u32..=u32::MAX {
        if let Some(inst) = Inst::decode(bits) {
            // Re-encode canonicalizes should-be bits; assert it decodes back,
            // not exact word equality.
            let enc = inst
                .clone()
                .encode()
                .expect("decoded instruction re-encodes");
            assert_eq!(Inst::decode(enc), Some(inst), "bits = {bits:#010x}");
        }
    }
}
