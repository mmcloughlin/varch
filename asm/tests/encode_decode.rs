use asm::types::{Add64AddsubShift, AddAddsubShiftOp, Gpr};
use asm::{Inst, Mapping};

#[test]
fn add_64_addsub_shift() {
    // ADD X1, X2, X3, LSR #1
    let inst = Inst::Add64AddsubShift(Add64AddsubShift {
        xd: Gpr { index: 1 },
        xn: Gpr { index: 2 },
        xm: Gpr { index: 3 },
        shift: AddAddsubShiftOp::LSR,
        amount: 1,
    });
    let bits = 0x8b430441u32;
    assert_eq!(inst.encode(), Some(bits));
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
