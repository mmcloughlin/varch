struct Offsets {
    scaled: u16(0..32760 by 8),
    shifted: u8(1..64),
    both: u16(100..352 by 4),
}

mapping with_offsets (v: u16(0..32760 by 8)) <-> (w: bits(12)) {
    v <-> w,
}
