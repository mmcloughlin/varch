import types;
import operands;

mapping encdec_and_64_log_imm (asm: And64LogImm) <-> (enc: EncAnd64LogImm) {
    asm <-> And64LogImm { xd, xn, imm };
    xd <-> encdec_gpr_sp() <-> rd;
    xn <-> encdec_gpr() <-> rn;
    imm <-> LogicalImmediate64 { n, imms, immr };
    EncAnd64LogImm { n, imms, immr, rn, rd } <-> enc;
}
