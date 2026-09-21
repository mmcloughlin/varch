// A64 LDR (immediate), 64-bit, unsigned offset.
//
// The offset is always a multiple of eight, so the encoding stores it
// divided by eight to fit in twelve bits. Writing that division here is
// what tells the compiler how the two relate.

struct LdrPos {
    rt: Gpr,
    rn: Gpr,
    pimm: u16(0..32760 by 8),
}

struct EncLdrPos {
    imm12: bits(12),
    rn: bits(5),
    rt: bits(5),
}

mapping encdec_ldr_pos (asm: LdrPos) <-> (enc: EncLdrPos) {
    LdrPos { rt, rn, pimm }
      <-> EncLdrPos { imm12: pimm / 8, rn: encdec_gpr(rn), rt: encdec_gpr(rt) },
}
