import types;
import operands;

mapping encdec_madd_64a_dp_3src (asm: Madd64aDp3src) <-> (enc: EncMadd64aDp3src) {
    asm <-> Madd64aDp3src { xd, xn, xm, xa };
    xd <-> encdec_gpr() <-> rd;
    xn <-> encdec_gpr() <-> rn;
    xm <-> encdec_gpr() <-> rm;
    xa <-> encdec_gpr() <-> ra;
    EncMadd64aDp3src { rm, ra, rn, rd } <-> enc;
}
