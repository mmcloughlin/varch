struct Refinements {
    excluded: bits(3) where != 0b011,
    decimal: bits(3) where != 3,
    either_side: bits(3) where < 0b011 || > 0b011,
    negated: bits(3) where !(== 0b011),
    doubled: bits(3) where !!(== 0b011),
    bounded: u8(9) where >= 2 && <= 7 && != 4,
    grouped: bits(3) where (== 1 || == 2) && != 3,
    nested: bits(3) where == 1 || (== 2 || == 3),
    signed: i16(-8..7) where != -1,
    pair: (bits(3) where != 0b011, bits(2)),
}

mapping with_refined (x: bits(3) where != 0b011) <-> (y: u8(7) where != 3) {
    x <-> y,
}
