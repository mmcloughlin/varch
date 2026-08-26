import types;
import operands;

mapping encdec_add_64_addsub_shift (asm: Add64AddsubShift) <-> (enc: EncAdd64AddsubShift) {
    Add64AddsubShift { xd, xn, xm, shift, amount }
      <-> EncAdd64AddsubShift {
              shift: encdec_add_addsub_shift_op(shift),
              rm: encdec_gpr(xm),
              imm6: amount,
              rn: encdec_gpr(xn),
              rd: encdec_gpr(xd),
          },
}
