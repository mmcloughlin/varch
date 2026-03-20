enum Size {
    W,
    X,
}

struct Reg {
    size: Size,
    index: bits(5),
}

enum ExtendType {
    UXTB,
    UXTH,
    UXTW,
    LSL,
    UXTX,
    SXTB,
    SXTH,
    SXTW,
    SXTX,
}

struct ExtendSize {
    extend: ExtendType,
    size: Size,
}

mapping encdec_reg (reg: Reg) <-> (r: bits(5))
    context (back size: Size)
{
    reg <-> Reg { index: r, size: default(size) };
}

mapping encdec_reg_index (index: bits(5)) <-> (r: bits(5)) {
    index <-> r;
}

mapping encdec_extend_size (ext_size: ExtendSize) <-> (option: bits(3))
    context (back rd: bits(5), back rn: bits(5))
{
    match ext_size <-> option {
        ExtendSize { extend: ExtendType::UXTB, size: Size::W } <-> 0b000,
        ExtendSize { extend: ExtendType::UXTH, size: Size::W } <-> 0b001,
        ExtendSize { extend: ExtendType::UXTW, size: Size::W } <-> 0b010,
        ExtendSize { extend: ExtendType::LSL, size: Size::X } <-> 0b011 if rd == 0b11111 || rn == 0b11111,
        ExtendSize { extend: ExtendType::UXTX, size: Size::X } <-> 0b011,
        ExtendSize { extend: ExtendType::SXTB, size: Size::W } <-> 0b100,
        ExtendSize { extend: ExtendType::SXTH, size: Size::W } <-> 0b101,
        ExtendSize { extend: ExtendType::SXTW, size: Size::W } <-> 0b110,
        ExtendSize { extend: ExtendType::SXTX, size: Size::X } <-> 0b111,
    }
}

struct SubAddsubExt {
    rd: Reg,
    rn: Reg,
    rm: Reg,
    extend: ExtendType,
    amount: bits(3),
}

struct EncSubAddsubExt {
    rm: bits(5),
    option: bits(3),
    imm3: bits(3),
    rn: bits(5),
    rd: bits(5),
}

mapping encdec_sub_addsub_ext_64 (asm: SubAddsubExt) <-> (enc: EncSubAddsubExt) {
    asm <-> SubAddsubExt { rd, rn, rm, extend, amount };
    rd <-> encdec_reg(back size: Size::X) <-> rd_enc;
    rn <-> encdec_reg(back size: Size::X) <-> rn_enc;
    rm <-> Reg { size: rm_size, index: rm_index };
    rm_index <-> encdec_reg_index() <-> rm_enc;
    ExtendSize { extend, size: rm_size } <-> encdec_extend_size(back rd: rd_enc, back rn: rn_enc) <-> option;
    EncSubAddsubExt { rm: rm_enc, option, imm3: amount, rn: rn_enc, rd: rd_enc } <-> enc;
}
