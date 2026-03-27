enum Size {
    W,
    X,
}

struct Reg {
    size: Size,
    index: bits(5),
}

enum ShiftType {
    LSL,
    LSR,
    ASR,
}

mapping encdec_reg (reg: Reg) <-> (r: bits(5))
    context (back size: Size)
{
    reg <-> Reg { index: r, size: default(size) };
}

mapping encdec_shift_type (shift_type: ShiftType) <-> (shift: bits(2)) {
    match shift_type <-> shift {
        ShiftType::LSL <-> 0b00,
        ShiftType::LSR <-> 0b01,
        ShiftType::ASR <-> 0b10,
    }
}

struct AddAddsubShift {
    rd: Reg,
    rn: Reg,
    rm: Reg,
    shift_type: ShiftType,
    amount: bits(6),
}

struct EncAddAddsubShift {
    shift: bits(2),
    rm: bits(5),
    imm6: bits(6),
    rn: bits(5),
    rd: bits(5),
}

mapping encdec_add_addsub_shift_64 (asm: AddAddsubShift) <-> (enc: EncAddAddsubShift) {
    asm <-> AddAddsubShift { rd, rn, rm, shift_type, amount };
    rd <-> encdec_reg(back size: Size::X) <-> rd_enc;
    rn <-> encdec_reg(back size: Size::X) <-> rn_enc;
    rm <-> encdec_reg(back size: Size::X) <-> rm_enc;
    shift_type <-> encdec_shift_type() <-> shift;
    EncAddAddsubShift { shift, rm: rm_enc, imm6: amount, rn: rn_enc, rd: rd_enc } <-> enc;
}
