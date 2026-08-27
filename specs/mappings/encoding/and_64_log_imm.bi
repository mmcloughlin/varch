import types;
import operands;

mapping encdec_and_64_log_imm (asm: And64LogImm) <-> (enc: EncAnd64LogImm) {
    And64LogImm { xd, xn, imm: LogicalImmediate64 { n, immr, imms } }
      <-> EncAnd64LogImm {
              n,
              immr,
              imms,
              rn: encdec_gpr(xn),
              rd: encdec_gpr_sp(xd),
          },
}
