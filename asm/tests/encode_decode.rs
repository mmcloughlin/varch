use asm::Mapping;
use asm::types::{Add64AddsubShift, AddAddsubShiftOp, Gpr};

#[test]
fn add_64_addsub_shift() {
    // ADD X1, X2, X3, LSR #1
    let inst = Add64AddsubShift {
        xd: Gpr { index: 1 },
        xn: Gpr { index: 2 },
        xm: Gpr { index: 3 },
        shift: AddAddsubShiftOp::LSR,
        amount: 1,
    };
    let bits = 0x8b430441u32;
    assert_eq!(inst.clone().encode(), Some(bits));
    assert_eq!(Add64AddsubShift::decode(bits), Some(inst));
}
