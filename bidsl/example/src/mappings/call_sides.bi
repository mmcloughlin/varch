// A64 LDR (immediate), 32-bit, unsigned offset, related twice: once with the
// encoding as the clause's left end and once with the instruction there, so
// between them every call and every scale is written on both ends.

struct EncLdrPos32 {
    imm12: bits(12),
    rn: bits(5),
    rt: bits(5),
}

struct LdrPos32 {
    rt: Gpr,
    rn: Gpr,
    pimm: u16(0..16380 by 4),
}

mapping encdec_ldr_pos_32_enc_left (enc: EncLdrPos32) <-> (asm: LdrPos32) {
    EncLdrPos32 { imm12, rn: encdec_gpr(rn), rt: encdec_gpr(rt) }
      <-> LdrPos32 { rt, rn, pimm: imm12 * 4 },
}

mapping encdec_ldr_pos_32_asm_left (asm: LdrPos32) <-> (enc: EncLdrPos32) {
    LdrPos32 { rt, rn, pimm: imm12 * 4 }
      <-> EncLdrPos32 { imm12, rn: encdec_gpr(rn), rt: encdec_gpr(rt) },
}
