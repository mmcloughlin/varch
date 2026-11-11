// A64 PRFM (register).
//
// The encoding fixes the middle bit of `option`, so the `<extend>` table is
// keyed on the two bits it leaves free, as a tuple with the high bit first.

enum IndexExtend {
    Uxtw,
    Lsl,
    Sxtw,
    Sxtx,
}

mapping encdec_index_extend_x1x (option: (bits(1), bits(1))) <-> total (op: IndexExtend) {
    (0b0, 0b0) <-> IndexExtend::Uxtw,
    (0b0, 0b1) <-> IndexExtend::Lsl,
    (0b1, 0b0) <-> IndexExtend::Sxtw,
    (0b1, 0b1) <-> IndexExtend::Sxtx,
}

struct PrfmRegoff {
    m: bits(5),
    extend: IndexExtend,
}

struct EncPrfmRegoff {
    rm: bits(5),
    option_2: bits(1),
    option_0: bits(1),
}

mapping encdec_prfm_regoff (asm: PrfmRegoff) total <-> (enc: EncPrfmRegoff) {
    PrfmRegoff { m, extend: encdec_index_extend_x1x((option_2, option_0)) }
      <-> EncPrfmRegoff { rm: m, option_2, option_0 },
}
