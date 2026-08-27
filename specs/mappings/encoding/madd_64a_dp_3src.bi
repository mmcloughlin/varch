import types;
import operands;

mapping encdec_madd_64a_dp_3src (asm: Madd64aDp3src) <-> (enc: EncMadd64aDp3src) {
    Madd64aDp3src { xd, xn, xm, xa }
      <-> EncMadd64aDp3src {
              rm: encdec_gpr(xm),
              ra: encdec_gpr(xa),
              rn: encdec_gpr(xn),
              rd: encdec_gpr(xd),
          },
}
