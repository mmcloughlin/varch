// A64 LDRB (register), extended register.
//
// The `option` field is declared `bits(3) where != 0b011`: a three-bit
// field that never holds `0b011`.

enum ByteIndexExtend {
    Uxtw,
    Sxtw,
    Sxtx,
}

mapping encdec_byte_index_extend (op: ByteIndexExtend) total <-> (option: bits(3) where != 0b011) {
    ByteIndexExtend::Uxtw <-> 0b010,
    ByteIndexExtend::Sxtw <-> 0b110,
    ByteIndexExtend::Sxtx <-> 0b111,
}

struct LdrbExtended {
    m: bits(5),
    extend: ByteIndexExtend,
}

struct EncLdrbExtended {
    rm: bits(5),
    option: bits(3) where != 0b011,
}

mapping encdec_ldrb_extended (asm: LdrbExtended) total <-> (enc: EncLdrbExtended) {
    LdrbExtended { m, extend } <-> EncLdrbExtended { rm: m, option: encdec_byte_index_extend(extend) },
}
