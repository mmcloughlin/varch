use asm::Inst;
use asm::types::{
    Add64AddsubExt, Add64AddsubImm, Add64AddsubShift, AddAddsubExtOp, AddAddsubImmOp,
    AddAddsubShiftOp, Adds64AddsubShift, AddsAddsubShiftOp, And32LogImm, And32LogShift,
    And64LogImm, AndLogShiftOp, Gpr, GprSp, LogicalImmediate32, LogicalImmediate64,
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
fn decode_encode_round_trip() {
    for bits in 0u32..=u32::MAX {
        if let Some(inst) = Inst::decode(bits) {
            assert_eq!(inst.encode(), Some(bits), "bits = {bits:#010x}");
        }
    }
}
