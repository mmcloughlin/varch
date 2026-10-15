struct Operands {
    offset: i32(-1048576..1048575),
    scaled: u32(0..8388604 by 4),
    bit: bits(6),
}

struct Fields {
    immlo: bits(2),
    immhi: bits(19),
    b5: bits(1),
    b40: bits(5),
}

mapping concatenated (asm: Operands) <-> (enc: Fields) {
    Operands { offset: sint(immhi ++ immlo), scaled: (immhi ++ immlo) * 4, bit: b5 ++ b40 } <-> Fields { immlo, immhi, b5, b40 },
}
