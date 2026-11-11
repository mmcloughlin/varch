// A64 LDP, 64-bit, signed offset.
//
// The offset may be negative and is always a multiple of eight, so the
// encoding stores it divided by eight, as a seven-bit two's complement field.

struct LdpOff {
    rt: Gpr,
    rt2: Gpr,
    rn: Gpr,
    imm: i16(-512..504 by 8),
}

struct EncLdpOff {
    imm7: bits(7),
    rt2: bits(5),
    rn: bits(5),
    rt: bits(5),
}

mapping encdec_ldp_off (asm: LdpOff) total <-> (enc: EncLdpOff) {
    LdpOff { rt, rt2, rn, imm: sint(imm7) * 8 }
      <-> EncLdpOff { imm7, rt2: encdec_gpr(rt2), rn: encdec_gpr(rn), rt: encdec_gpr(rt) },
}
