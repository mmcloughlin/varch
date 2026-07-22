mapping split (imm: bits(7)) <-> (parts: (bits(4), bits(3))) {
    imm <-> encdec_split() <-> (hi, lo);
    (hi, lo) <-> parts;
}
