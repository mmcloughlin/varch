import types;
import operands;

mapping encdec_adds_64_addsub_shift (asm: Adds64AddsubShift) <-> (enc: EncAdds64AddsubShift) {
    asm <-> Adds64AddsubShift { xd, xn, xm, shift, amount };
    xd <-> encdec_gpr() <-> rd;
    xn <-> encdec_gpr() <-> rn;
    xm <-> encdec_gpr() <-> rm;
    shift <-> encdec_adds_addsub_shift_op() <-> shift_enc;
    EncAdds64AddsubShift { shift: shift_enc, rm, imm6: amount, rn, rd } <-> enc;
}
