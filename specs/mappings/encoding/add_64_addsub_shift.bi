import types;
import operands;

mapping encdec_add_64_addsub_shift (asm: Add64AddsubShift) <-> (enc: EncAdd64AddsubShift) {
    asm <-> Add64AddsubShift { xd, xn, xm, shift, amount };
    xd <-> encdec_gpr() <-> rd;
    xn <-> encdec_gpr() <-> rn;
    xm <-> encdec_gpr() <-> rm;
    shift <-> encdec_add_addsub_shift_op() <-> shift_enc;
    EncAdd64AddsubShift { shift: shift_enc, rm, imm6: amount, rn, rd } <-> enc;
}
