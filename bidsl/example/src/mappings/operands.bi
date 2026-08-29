// Operands the encodings share.

struct Gpr {
    index: bits(5),
}

mapping encdec_gpr (reg: Gpr) <-> (r: bits(5)) {
    Gpr { index: r } <-> r,
}
