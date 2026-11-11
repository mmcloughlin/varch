// A64 UMULH, 64-bit.
//
// The encoding has a register field this instruction does not use. Writing
// `default(0b11111)` puts that value in when building an encoding, and
// ignores whatever is there when reading one.

struct Umulh64Dp3src {
    xd: Gpr,
    xn: Gpr,
    xm: Gpr,
}

struct EncUmulh64Dp3src {
    rm: bits(5),
    ra: bits(5),
    rn: bits(5),
    rd: bits(5),
}

mapping encdec_umulh_64_dp_3src (asm: Umulh64Dp3src) total <-> (enc: EncUmulh64Dp3src) {
    Umulh64Dp3src { xd, xn, xm }
      <-> EncUmulh64Dp3src {
              rm: encdec_gpr(xm),
              ra: default(0b11111),
              rn: encdec_gpr(xn),
              rd: encdec_gpr(xd),
          },
}
