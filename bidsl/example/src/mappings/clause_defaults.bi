// Two clauses that default one field to different values.
//
// An encoding is preferred when `pad` holds the default of the clause that
// matches it: 0 for the plain kind, and 1 for the stack kind.

enum Kind {
    Plain,
    Stack,
}

struct Asm {
    kind: Kind,
    r: Gpr,
}

struct Enc {
    kind: Kind,
    pad: bits(1),
    f: bits(5),
}

mapping encdec_kinds (asm: Asm) <-> (enc: Enc) {
    Asm { kind: Kind::Plain, r } <-> Enc { kind: Kind::Plain, pad: default(0b0), f: encdec_gpr(r) },
    Asm { kind: Kind::Stack, r } <-> Enc { kind: Kind::Stack, pad: default(0b1), f: encdec_gpr(r) },
}
