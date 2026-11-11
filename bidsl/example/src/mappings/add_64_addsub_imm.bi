// A64 ADD (immediate), 64-bit.
//
// Instruction immediate is itself a struct, demonstrating nested destructuring.
// Shift is an enum implemented with its own variant-to-bits mapping.

struct Imm12 {
    value: bits(12),
}

enum AddAddsubImmShiftOp {
    Lsl0,
    Lsl12,
}

struct Add64AddsubImm {
    xd: Gpr,
    xn: Gpr,
    imm: Imm12,
    shift: AddAddsubImmShiftOp,
}

struct EncAdd64AddsubImm {
    sh: bits(1),
    imm12: bits(12),
    rn: bits(5),
    rd: bits(5),
}

mapping encdec_add_addsub_imm_shift_op (op: AddAddsubImmShiftOp) total <-> (sh: bits(1)) {
    AddAddsubImmShiftOp::Lsl0 <-> 0b0,
    AddAddsubImmShiftOp::Lsl12 <-> 0b1,
}

mapping encdec_add_64_addsub_imm (asm: Add64AddsubImm) total <-> (enc: EncAdd64AddsubImm) {
    Add64AddsubImm { xd, xn, imm: Imm12 { value: imm12 }, shift }
      <-> EncAdd64AddsubImm {
              sh: encdec_add_addsub_imm_shift_op(shift),
              imm12,
              rn: encdec_gpr(xn),
              rd: encdec_gpr(xd),
          },
}
