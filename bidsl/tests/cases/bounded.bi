struct Bounds {
    small: u8(4),
    wide: u16(1000),
    wider: u32(100000),
}

mapping with_bounds (x: u8(4)) <-> (y: u8(4)) {
    x <-> y,
}
