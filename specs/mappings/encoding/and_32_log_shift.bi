import types;
import operands;
import primitives;

mapping encdec_and_32_log_shift (asm: And32LogShift) <-> (enc: EncAnd32LogShift) {
    asm <-> And32LogShift { wd, wn, wm, shift, amount };
    wd <-> encdec_gpr() <-> rd;
    wn <-> encdec_gpr() <-> rn;
    wm <-> encdec_gpr() <-> rm;
    shift <-> encdec_and_log_shift_op() <-> shift_enc;
    amount <-> encdec_u8max() <-> imm6;
    EncAnd32LogShift { shift: shift_enc, rm, imm6, rn, rd } <-> enc;
}
