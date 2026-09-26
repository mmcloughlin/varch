struct Offsets {
    unscaled: i16(-256..255),
    scaled: i16(-512..504 by 8),
}

struct Fields {
    a: bits(9),
    b: bits(7),
}

mapping signed_offsets (o: Offsets) <-> (f: Fields) {
    Offsets { unscaled: sint(a), scaled: sint(b) * 8 } <-> Fields { a, b },
}
