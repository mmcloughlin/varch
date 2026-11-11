// A64 ADR and ADRP, and TBZ's bit number.
//
// Each stores one operand in two fields, and the clause concatenates them as
// the decode pseudocode does, the high part first.

struct Adr {
    xd: Gpr,
    label: i32(-1048576..1048575),
}

struct EncAdr {
    immlo: bits(2),
    immhi: bits(19),
    rd: bits(5),
}

mapping encdec_adr (asm: Adr) total <-> (enc: EncAdr) {
    Adr { xd, label: sint(immhi ++ immlo) }
      <-> EncAdr { immlo, immhi, rd: encdec_gpr(xd) },
}

struct Adrp {
    xd: Gpr,
    label: i64(-4294967296..4294963200 by 4096),
}

mapping encdec_adrp (asm: Adrp) total <-> (enc: EncAdr) {
    Adrp { xd, label: sint(immhi ++ immlo) * 4096 }
      <-> EncAdr { immlo, immhi, rd: encdec_gpr(xd) },
}

struct Tbz {
    rt: Gpr,
    imm: bits(6),
    label: i16(-32768..32764 by 4),
}

struct EncTbz {
    b5: bits(1),
    b40: bits(5),
    imm14: bits(14),
    rt: bits(5),
}

mapping encdec_tbz (asm: Tbz) total <-> (enc: EncTbz) {
    Tbz { rt, imm: b5 ++ b40, label: sint(imm14) * 4 }
      <-> EncTbz { b5, b40, imm14, rt: encdec_gpr(rt) },
}
