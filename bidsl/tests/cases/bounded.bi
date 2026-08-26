struct Bounds {
    small: u8(4),
    wide: u16(1000),
}

mapping widen (x: u8(SMALL)) <-> (y: u8(BIG)) {
    x <-> y,
}
