struct Empty {}

mapping enc_empty (e: Empty) <-> (b: bits(4)) {
    Empty {} <-> 0b0000,
}
