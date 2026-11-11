// A64 LDUR, 64-bit.
//
// The byte offset may be negative, so the encoding stores it as a nine-bit
// two's complement field, which the clause reads with `sint`.

struct Ldur {
    rt: Gpr,
    rn: Gpr,
    simm: i16(-256..255),
}

struct EncLdur {
    imm9: bits(9),
    rn: bits(5),
    rt: bits(5),
}

mapping encdec_ldur (asm: Ldur) total <-> (enc: EncLdur) {
    Ldur { rt, rn, simm: sint(imm9) }
      <-> EncLdur { imm9, rn: encdec_gpr(rn), rt: encdec_gpr(rt) },
}
