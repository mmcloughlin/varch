// A predicate narrowing a progression rather than a whole field: the values
// `4` to `7`, except `5`.

enum HighHalf {
    Four,
    Six,
    Seven,
}

mapping encdec_high_half (h: HighHalf) total <-> (v: u8(4..7) where != 5) {
    HighHalf::Four <-> 0b100,
    HighHalf::Six <-> 0b110,
    HighHalf::Seven <-> 0b111,
}
