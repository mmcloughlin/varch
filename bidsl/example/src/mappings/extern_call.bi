// Use of a type and mapping defined externally to bidsl.
//
// The `Ordered` type and `encdec_ordered` mapping are declared in `ordered.bi`
// and implemented in Rust, in `ordered.rs`.

struct Bounds {
    o: Ordered,
    r: Gpr,
}

struct EncBounds {
    lo: bits(2),
    hi: bits(2),
    rn: bits(5),
}

mapping encdec_bounds (asm: Bounds) total <-> (enc: EncBounds) {
    Bounds { o: encdec_ordered((lo, hi)), r } <-> EncBounds { lo, hi, rn: encdec_gpr(r) },
}
