struct Gpr {
    index: bits(5),
}

enum AddAddsubShiftOp {
    LSL,
    LSR,
    ASR,
}

mapping encdec_gpr (reg: Gpr) <-> (r: bits(5)) {
    reg <-> Gpr { index: r };
}

mapping encdec_add_addsub_shift_op (op: AddAddsubShiftOp) <-> (shift: bits(2)) {
    match op <-> shift {
        AddAddsubShiftOp::LSL <-> 0b00,
        AddAddsubShiftOp::LSR <-> 0b01,
        AddAddsubShiftOp::ASR <-> 0b10,
    }
}

struct Add64AddsubShift {
    xd: Gpr,
    xn: Gpr,
    xm: Gpr,
    shift: AddAddsubShiftOp,
    amount: bits(6),
}

struct EncAdd64AddsubShift {
    shift: bits(2),
    rm: bits(5),
    imm6: bits(6),
    rn: bits(5),
    rd: bits(5),
}

mapping encdec_add_64_addsub_shift (asm: Add64AddsubShift) <-> (enc: EncAdd64AddsubShift) {
    asm <-> Add64AddsubShift { xd, xn, xm, shift, amount };
    xd <-> encdec_gpr() <-> rd;
    xn <-> encdec_gpr() <-> rn;
    xm <-> encdec_gpr() <-> rm;
    shift <-> encdec_add_addsub_shift_op() <-> shift_enc;
    EncAdd64AddsubShift { shift: shift_enc, rm, imm6: amount, rn, rd } <-> enc;
}
