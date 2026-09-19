// A64 LDR (immediate), 64-bit, unsigned offset.

struct LdrPos {
    rt: Gpr,
    rn: Gpr,
    pimm: u16(0..32760 by 8),
}
