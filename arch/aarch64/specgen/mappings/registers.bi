mapping encdec_gpr (reg: Gpr) <-> (r: bits(5)) {
    Gpr { index: r } <-> r,
}

mapping encdec_gpr_sp (reg: GprSp) <-> (r: bits(5)) {
    GprSp { index: r } <-> r,
}
