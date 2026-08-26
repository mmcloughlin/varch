import types;
import operands;
import builtins;

mapping encdec_and_32_log_shift (asm: And32LogShift) <-> (enc: EncAnd32LogShift) {
    And32LogShift { wd, wn, wm, shift, amount }
      <-> EncAnd32LogShift {
              shift: encdec_and_log_shift_op(shift),
              rm: encdec_gpr(wm),
              imm6: encdec_u8max(amount),
              rn: encdec_gpr(wn),
              rd: encdec_gpr(wd),
          },
}
