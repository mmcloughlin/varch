// A64 ADD (shifted register), 64-bit.
//
// The shift is one of three named cases, and a mapping of its own says
// which two bits stand for each. The shift amount needs no mapping: it is
// copied into the field as it is.

enum AddAddsubShiftOp {
    Lsl,
    Lsr,
    Asr,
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

mapping encdec_add_addsub_shift_op (op: AddAddsubShiftOp) total <-> (shift: bits(2)) {
    AddAddsubShiftOp::Lsl <-> 0b00,
    AddAddsubShiftOp::Lsr <-> 0b01,
    AddAddsubShiftOp::Asr <-> 0b10,
}

mapping encdec_add_64_addsub_shift (asm: Add64AddsubShift) total <-> (enc: EncAdd64AddsubShift) {
    Add64AddsubShift { xd, xn, xm, shift, amount }
      <-> EncAdd64AddsubShift {
              shift: encdec_add_addsub_shift_op(shift),
              rm: encdec_gpr(xm),
              imm6: amount,
              rn: encdec_gpr(xn),
              rd: encdec_gpr(xd),
          },
}
