import types;
import operands;

mapping encdec_adds_64_addsub_shift (asm: Adds64AddsubShift) <-> (enc: EncAdds64AddsubShift) {
    Adds64AddsubShift { xd, xn, xm, shift, amount }
      <-> EncAdds64AddsubShift {
              shift: encdec_adds_addsub_shift_op(shift),
              rm: encdec_gpr(xm),
              imm6: amount,
              rn: encdec_gpr(xn),
              rd: encdec_gpr(xd),
          },
}
