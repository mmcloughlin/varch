import types;
import operands;

mapping encdec_and_32_log_imm (asm: And32LogImm) <-> (enc: EncAnd32LogImm) {
    asm <-> And32LogImm { wd, wn, imm };
    wd <-> encdec_gpr_sp() <-> rd;
    wn <-> encdec_gpr() <-> rn;
    imm <-> LogicalImmediate32 { immr, imms };
    EncAnd32LogImm { immr, imms, rn, rd } <-> enc;
}
