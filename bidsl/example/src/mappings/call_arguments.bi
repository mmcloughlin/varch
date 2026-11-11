// A64 AND (immediate), 64-bit.
//
// One call takes the three fields that hold the bitmask immediate. The two
// mappings pass them as a tuple and as a struct, and each callee regroups
// them into the one operand.

struct EncAnd64LogImm {
    n: bits(1),
    immr: bits(6),
    imms: bits(6),
    rn: bits(5),
    rd: bits(5),
}

struct Bitmask {
    n: bits(1),
    immr: bits(6),
    imms: bits(6),
}

struct And64LogImm {
    xd: Gpr,
    xn: Gpr,
    imm: Bitmask,
}

mapping encdec_bitmask_tuple (fields: (bits(1), bits(6), bits(6))) <-> total (imm: Bitmask) {
    (n, immr, imms) <-> Bitmask { n, immr, imms },
}

mapping encdec_and_64_log_imm_tuple (asm: And64LogImm) total <-> (enc: EncAnd64LogImm) {
    And64LogImm { xd, xn, imm: encdec_bitmask_tuple((n, immr, imms)) }
      <-> EncAnd64LogImm { n, immr, imms, rn: encdec_gpr(xn), rd: encdec_gpr(xd) },
}

struct BitmaskFields {
    n: bits(1),
    immr: bits(6),
    imms: bits(6),
}

mapping encdec_bitmask_struct (fields: BitmaskFields) <-> total (imm: Bitmask) {
    BitmaskFields { n, immr, imms } <-> Bitmask { n, immr, imms },
}

mapping encdec_and_64_log_imm_struct (asm: And64LogImm) total <-> (enc: EncAnd64LogImm) {
    And64LogImm { xd, xn, imm: encdec_bitmask_struct(BitmaskFields { n, immr, imms }) }
      <-> EncAnd64LogImm { n, immr, imms, rn: encdec_gpr(xn), rd: encdec_gpr(xd) },
}
