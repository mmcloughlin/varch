import types;
import operands;

mapping encdec_and_32_log_imm (asm: And32LogImm) <-> (enc: EncAnd32LogImm) {
    And32LogImm { wd, wn, imm: LogicalImmediate32 { immr, imms } }
      <-> EncAnd32LogImm {
              immr,
              imms,
              rn: encdec_gpr(wn),
              rd: encdec_gpr_sp(wd),
          },
}
