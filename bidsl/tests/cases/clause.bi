struct Gpr {
    index: bits(5),
}

struct Umulh {
    xd: Gpr,
    xn: Gpr,
}

struct EncUmulh {
    ra: bits(5),
    rn: bits(5),
    rd: bits(5),
}

mapping encdec_gpr (reg: Gpr) <-> (r: bits(5)) {
    Gpr { index: r } <-> r,
}

mapping encdec_umulh (asm: Umulh) <-> (enc: EncUmulh) {
    Umulh { xd, xn }
      <-> EncUmulh { ra: default(0b11111), rn: encdec_gpr(xn), rd: encdec_gpr(xd) },
}
