mapping guarded (a: bits(3)) <-> (b: bits(3)) {
    0b001 if a != 0b111 <-> 0b010 if b == 0b010,
    0b001 <-> 0b011,
}
