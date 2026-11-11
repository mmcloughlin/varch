// A64 B.
//
// The offset from the branch is a multiple of four, so the encoding stores
// it divided by four as a 26-bit two's complement field.

struct B {
    label: i32(-134217728..134217724 by 4),
}

struct EncB {
    imm26: bits(26),
}

mapping encdec_b (asm: B) total <-> (enc: EncB) {
    B { label: sint(imm26) * 4 } <-> EncB { imm26 },
}
