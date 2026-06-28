import types;
import operands;
import primitives;

mapping encdec_umulh_64_dp_3src (asm: Umulh64Dp3src) <-> (enc: EncUmulh64Dp3src) {
    asm <-> Umulh64Dp3src { xd, xn, xm };
    xd <-> encdec_gpr() <-> rd;
    xn <-> encdec_gpr() <-> rn;
    xm <-> encdec_gpr() <-> rm;
    EncUmulh64Dp3src { rm, ra: default(0b11111), rn, rd } <-> enc;
}
