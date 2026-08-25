mapping guarded (a: bits(3)) <-> (b: bits(3)) {
    match a <-> b {
        0b001 <-> 0b010 if b == 0b010 || b == 0b011,
        0b001 <-> 0b011,
    }
}
