mapping guarded (a: bits(3)) <-> (b: bits(3))
    context (back x: bits(5), back y: bits(5))
{
    match a <-> b {
        0b001 <-> 0b010 if x == 0b11111 || y == 0b11111,
        0b001 <-> 0b011,
    }
}
