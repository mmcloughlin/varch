import types;
import operands;

mapping encdec_csel_64_condsel (asm: Csel64Condsel) <-> (enc: EncCsel64Condsel) {
    Csel64Condsel { xd, xn, xm, cond }
      <-> EncCsel64Condsel {
              rm: encdec_gpr(xm),
              cond: encdec_csel_op(cond),
              rn: encdec_gpr(xn),
              rd: encdec_gpr(xd),
          },
}
