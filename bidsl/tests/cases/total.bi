extern mapping encdec_opaque (x: bits(2)) <-> total (y: bits(2));

mapping total_left (a: bits(8)) total <-> (b: bits(8)) {
    a <-> b,
}

mapping total_both (a: bits(8)) total <-> total (b: bits(8)) {
    a <-> b,
}
