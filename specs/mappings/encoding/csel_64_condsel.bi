import types;
import operands;

mapping encdec_csel_64_condsel (asm: Csel64Condsel) <-> (enc: EncCsel64Condsel) {
    asm <-> Csel64Condsel { xd, xn, xm, cond };
    xd <-> encdec_gpr() <-> rd;
    xn <-> encdec_gpr() <-> rn;
    xm <-> encdec_gpr() <-> rm;
    cond <-> encdec_csel_op() <-> cond_enc;
    EncCsel64Condsel { rm, cond: cond_enc, rn, rd } <-> enc;
}
