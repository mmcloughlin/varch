// A call to a mapping with a non-trivial preference.
//
// The caller inherits preferences from the mappings it calls.

struct Small {
    u: bits(2),
}

struct Outer {
    s: Small,
    r: Gpr,
}

struct EncOuter {
    pad: bits(1),
    u: bits(2),
    rn: bits(5),
}

mapping encdec_small (fields: (bits(1), bits(2))) <-> total (s: Small) {
    (default(0b0), u) <-> Small { u },
}

mapping encdec_outer (asm: Outer) total <-> (enc: EncOuter) {
    Outer { s: encdec_small((pad, u)), r } <-> EncOuter { pad, u, rn: encdec_gpr(r) },
}
