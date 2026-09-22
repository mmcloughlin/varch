struct Offsets {
    scaled: u16(0..32760 by 8),
    shifted: u16(1024..2047),
}

struct Fields {
    a: bits(12),
    b: bits(10),
}

mapping with_arith (asm: Offsets) <-> (enc: Fields) {
    Offsets { scaled, shifted } <-> Fields { a: scaled / 8, b: shifted - 1024 },
}

mapping from_index (asm: Offsets) <-> (enc: Fields) {
    Offsets { scaled: a * 8, shifted: b + 1024 } <-> Fields { a, b },
}
