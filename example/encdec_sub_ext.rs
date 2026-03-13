#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    W,
    X,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reg {
    pub size: Size,
    pub index: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtendType {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtendSize {
    pub extend: ExtendType,
    pub size: Size,
}

pub fn encdec_reg_fwd(reg: Reg) -> Option<u8> {
    let Reg { index: r, size: _ } = reg;
    return Some(r);
}

pub fn encdec_reg_back(r: u8, size: Size) -> Option<Reg> {
    let reg = Reg { index: r, size: size };
    return Some(reg);
}

pub fn encdec_reg_index_fwd(index: u8) -> Option<u8> {
    let r = index;
    return Some(r);
}

pub fn encdec_reg_index_back(r: u8) -> Option<u8> {
    let index = r;
    return Some(index);
}

pub fn encdec_extend_size_fwd(ext_size: ExtendSize) -> Option<u8> {
    let option = match ext_size {
        ExtendSize { extend: ExtendType::UXTB, size: Size::W } => Some(0b000),
        ExtendSize { extend: ExtendType::UXTH, size: Size::W } => Some(0b001),
        ExtendSize { extend: ExtendType::UXTW, size: Size::W } => Some(0b010),
        ExtendSize { extend: ExtendType::LSL, size: Size::X } => Some(0b011),
        ExtendSize { extend: ExtendType::UXTX, size: Size::X } => Some(0b011),
        ExtendSize { extend: ExtendType::SXTB, size: Size::W } => Some(0b100),
        ExtendSize { extend: ExtendType::SXTH, size: Size::W } => Some(0b101),
        ExtendSize { extend: ExtendType::SXTW, size: Size::W } => Some(0b110),
        ExtendSize { extend: ExtendType::SXTX, size: Size::X } => Some(0b111),
        _ => None,
    }?;
    return Some(option);
}

pub fn encdec_extend_size_back(option: u8, rd: u8, rn: u8) -> Option<ExtendSize> {
    let ext_size = match option {
        0b000 => Some(ExtendSize { extend: ExtendType::UXTB, size: Size::W }),
        0b001 => Some(ExtendSize { extend: ExtendType::UXTH, size: Size::W }),
        0b010 => Some(ExtendSize { extend: ExtendType::UXTW, size: Size::W }),
        0b011 if ((rd == 0b11111) || (rn == 0b11111)) => Some(ExtendSize { extend: ExtendType::LSL, size: Size::X }),
        0b011 => Some(ExtendSize { extend: ExtendType::UXTX, size: Size::X }),
        0b100 => Some(ExtendSize { extend: ExtendType::SXTB, size: Size::W }),
        0b101 => Some(ExtendSize { extend: ExtendType::SXTH, size: Size::W }),
        0b110 => Some(ExtendSize { extend: ExtendType::SXTW, size: Size::W }),
        0b111 => Some(ExtendSize { extend: ExtendType::SXTX, size: Size::X }),
        _ => None,
    }?;
    return Some(ext_size);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubExt {
    pub rd: Reg,
    pub rn: Reg,
    pub rm: Reg,
    pub extend: ExtendType,
    pub amount: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncSubExt {
    pub rm: u8,
    pub option: u8,
    pub imm3: u8,
    pub rn: u8,
    pub rd: u8,
}

pub fn encdec_sub_ext_fwd(asm: SubExt) -> Option<EncSubExt> {
    let SubExt { rd: rd, rn: rn, rm: rm, extend: extend, amount: amount } = asm;
    let rd_enc = encdec_reg_fwd(rd)?;
    let rn_enc = encdec_reg_fwd(rn)?;
    let Reg { size: rm_size, index: rm_index } = rm;
    let rm_enc = encdec_reg_index_fwd(rm_index)?;
    let option = encdec_extend_size_fwd(ExtendSize { extend: extend, size: rm_size })?;
    let enc = EncSubExt { rm: rm_enc, option: option, imm3: amount, rn: rn_enc, rd: rd_enc };
    return Some(enc);
}

pub fn encdec_sub_ext_back(enc: EncSubExt) -> Option<SubExt> {
    let EncSubExt { rm: rm_enc, option: option, imm3: amount, rn: rn_enc, rd: rd_enc } = enc;
    let ExtendSize { extend: extend, size: rm_size } = encdec_extend_size_back(option, rd_enc, rn_enc)?;
    let rm_index = encdec_reg_index_back(rm_enc)?;
    let rm = Reg { size: rm_size, index: rm_index };
    let rn = encdec_reg_back(rn_enc, Size::X)?;
    let rd = encdec_reg_back(rd_enc, Size::X)?;
    let asm = SubExt { rd: rd, rn: rn, rm: rm, extend: extend, amount: amount };
    return Some(asm);
}
