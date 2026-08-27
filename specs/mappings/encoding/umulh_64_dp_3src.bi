import types;
import operands;
import builtins;

mapping encdec_umulh_64_dp_3src (asm: Umulh64Dp3src) <-> (enc: EncUmulh64Dp3src) {
    Umulh64Dp3src { xd, xn, xm }
      <-> EncUmulh64Dp3src {
              rm: encdec_gpr(xm),
              ra: default(0b11111),
              rn: encdec_gpr(xn),
              rd: encdec_gpr(xd),
          },
}
