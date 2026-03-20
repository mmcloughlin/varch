use vstd::prelude::*;

verus! {

#[derive(Debug, PartialEq, Eq)]
pub enum Size {
    W,
    X,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Reg {
    pub size: Size,
    pub index: u8,
}

#[derive(Debug, PartialEq, Eq)]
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

#[derive(Debug, PartialEq, Eq)]
pub struct ExtendSize {
    pub extend: ExtendType,
    pub size: Size,
}

spec fn spec_encdec_reg_fwd(reg: Reg) -> Option<u8> {
    let Reg { index: r, size: _ } = reg;
    Some(r)
}

exec fn encdec_reg_fwd(reg: Reg) -> Option<u8>
    returns
        spec_encdec_reg_fwd(reg),
{
    let Reg { index: r, size: _ } = reg;
    Some(r)
}

spec fn spec_encdec_reg_back(r: u8, size: Size) -> Option<Reg> {
    let reg = Reg { index: r, size: size };
    Some(reg)
}

exec fn encdec_reg_back(r: u8, size: Size) -> Option<Reg>
    returns
        spec_encdec_reg_back(r, size),
{
    let reg = Reg { index: r, size: size };
    Some(reg)
}

proof fn lemma_encdec_reg_decode_encode_round_trip(r: u8, size: Size)
    ensures
        spec_encdec_reg_back(r, size) matches Some(reg) ==> spec_encdec_reg_fwd(reg) == Some(r),
{
}

spec fn spec_encdec_reg_index_fwd(index: u8) -> Option<u8> {
    let r = index;
    Some(r)
}

exec fn encdec_reg_index_fwd(index: u8) -> Option<u8>
    returns
        spec_encdec_reg_index_fwd(index),
{
    let r = index;
    Some(r)
}

spec fn spec_encdec_reg_index_back(r: u8) -> Option<u8> {
    let index = r;
    Some(index)
}

exec fn encdec_reg_index_back(r: u8) -> Option<u8>
    returns
        spec_encdec_reg_index_back(r),
{
    let index = r;
    Some(index)
}

proof fn lemma_encdec_reg_index_decode_encode_round_trip(r: u8)
    ensures
        spec_encdec_reg_index_back(r) matches Some(index) ==> spec_encdec_reg_index_fwd(index)
            == Some(r),
{
}

spec fn spec_encdec_extend_size_fwd(ext_size: ExtendSize) -> Option<u8> {
    match match ext_size {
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
    } {
        Some(option) => { Some(option) },
        _ => None,
    }
}

exec fn encdec_extend_size_fwd(ext_size: ExtendSize) -> Option<u8>
    returns
        spec_encdec_extend_size_fwd(ext_size),
{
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
    Some(option)
}

spec fn spec_encdec_extend_size_back(option: u8, rd: u8, rn: u8) -> Option<ExtendSize> {
    match match option {
        0b000 => Some(ExtendSize { extend: ExtendType::UXTB, size: Size::W }),
        0b001 => Some(ExtendSize { extend: ExtendType::UXTH, size: Size::W }),
        0b010 => Some(ExtendSize { extend: ExtendType::UXTW, size: Size::W }),
        0b011 if ((rd == 0b11111) || (rn == 0b11111)) => Some(
            ExtendSize { extend: ExtendType::LSL, size: Size::X },
        ),
        0b011 => Some(ExtendSize { extend: ExtendType::UXTX, size: Size::X }),
        0b100 => Some(ExtendSize { extend: ExtendType::SXTB, size: Size::W }),
        0b101 => Some(ExtendSize { extend: ExtendType::SXTH, size: Size::W }),
        0b110 => Some(ExtendSize { extend: ExtendType::SXTW, size: Size::W }),
        0b111 => Some(ExtendSize { extend: ExtendType::SXTX, size: Size::X }),
        _ => None,
    } {
        Some(ext_size) => { Some(ext_size) },
        _ => None,
    }
}

exec fn encdec_extend_size_back(option: u8, rd: u8, rn: u8) -> Option<ExtendSize>
    returns
        spec_encdec_extend_size_back(option, rd, rn),
{
    let ext_size = match option {
        0b000 => Some(ExtendSize { extend: ExtendType::UXTB, size: Size::W }),
        0b001 => Some(ExtendSize { extend: ExtendType::UXTH, size: Size::W }),
        0b010 => Some(ExtendSize { extend: ExtendType::UXTW, size: Size::W }),
        0b011 if ((rd == 0b11111) || (rn == 0b11111)) => Some(
            ExtendSize { extend: ExtendType::LSL, size: Size::X },
        ),
        0b011 => Some(ExtendSize { extend: ExtendType::UXTX, size: Size::X }),
        0b100 => Some(ExtendSize { extend: ExtendType::SXTB, size: Size::W }),
        0b101 => Some(ExtendSize { extend: ExtendType::SXTH, size: Size::W }),
        0b110 => Some(ExtendSize { extend: ExtendType::SXTW, size: Size::W }),
        0b111 => Some(ExtendSize { extend: ExtendType::SXTX, size: Size::X }),
        _ => None,
    }?;
    Some(ext_size)
}

proof fn lemma_encdec_extend_size_decode_encode_round_trip(option: u8, rd: u8, rn: u8)
    ensures
        spec_encdec_extend_size_back(option, rd, rn) matches Some(ext_size)
            ==> spec_encdec_extend_size_fwd(ext_size) == Some(option),
{
}

#[derive(Debug, PartialEq, Eq)]
pub struct SubAddsubExt {
    pub rd: Reg,
    pub rn: Reg,
    pub rm: Reg,
    pub extend: ExtendType,
    pub amount: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub struct EncSubAddsubExt {
    pub rm: u8,
    pub option: u8,
    pub imm3: u8,
    pub rn: u8,
    pub rd: u8,
}

spec fn spec_encdec_sub_addsub_ext_64_fwd(asm: SubAddsubExt) -> Option<EncSubAddsubExt> {
    let SubAddsubExt { rd: rd, rn: rn, rm: rm, extend: extend, amount: amount } = asm;
    match spec_encdec_reg_fwd(rd) {
        Some(rd_enc) => {
            match spec_encdec_reg_fwd(rn) {
                Some(rn_enc) => {
                    let Reg { size: rm_size, index: rm_index } = rm;
                    match spec_encdec_reg_index_fwd(rm_index) {
                        Some(rm_enc) => {
                            match spec_encdec_extend_size_fwd(
                                ExtendSize { extend: extend, size: rm_size },
                            ) {
                                Some(option) => {
                                    let enc = EncSubAddsubExt {
                                        rm: rm_enc,
                                        option: option,
                                        imm3: amount,
                                        rn: rn_enc,
                                        rd: rd_enc,
                                    };
                                    Some(enc)
                                },
                                _ => None,
                            }
                        },
                        _ => None,
                    }
                },
                _ => None,
            }
        },
        _ => None,
    }
}

exec fn encdec_sub_addsub_ext_64_fwd(asm: SubAddsubExt) -> Option<EncSubAddsubExt>
    returns
        spec_encdec_sub_addsub_ext_64_fwd(asm),
{
    let SubAddsubExt { rd: rd, rn: rn, rm: rm, extend: extend, amount: amount } = asm;
    let rd_enc = encdec_reg_fwd(rd)?;
    let rn_enc = encdec_reg_fwd(rn)?;
    let Reg { size: rm_size, index: rm_index } = rm;
    let rm_enc = encdec_reg_index_fwd(rm_index)?;
    let option = encdec_extend_size_fwd(ExtendSize { extend: extend, size: rm_size })?;
    let enc = EncSubAddsubExt { rm: rm_enc, option: option, imm3: amount, rn: rn_enc, rd: rd_enc };
    Some(enc)
}

spec fn spec_encdec_sub_addsub_ext_64_back(enc: EncSubAddsubExt) -> Option<SubAddsubExt> {
    let EncSubAddsubExt { rm: rm_enc, option: option, imm3: amount, rn: rn_enc, rd: rd_enc } = enc;
    match spec_encdec_extend_size_back(option, rd_enc, rn_enc) {
        Some(ExtendSize { extend: extend, size: rm_size }) => {
            match spec_encdec_reg_index_back(rm_enc) {
                Some(rm_index) => {
                    let rm = Reg { size: rm_size, index: rm_index };
                    match spec_encdec_reg_back(rn_enc, Size::X) {
                        Some(rn) => {
                            match spec_encdec_reg_back(rd_enc, Size::X) {
                                Some(rd) => {
                                    let asm = SubAddsubExt {
                                        rd: rd,
                                        rn: rn,
                                        rm: rm,
                                        extend: extend,
                                        amount: amount,
                                    };
                                    Some(asm)
                                },
                                _ => None,
                            }
                        },
                        _ => None,
                    }
                },
                _ => None,
            }
        },
        _ => None,
    }
}

exec fn encdec_sub_addsub_ext_64_back(enc: EncSubAddsubExt) -> Option<SubAddsubExt>
    returns
        spec_encdec_sub_addsub_ext_64_back(enc),
{
    let EncSubAddsubExt { rm: rm_enc, option: option, imm3: amount, rn: rn_enc, rd: rd_enc } = enc;
    let ExtendSize { extend: extend, size: rm_size } = encdec_extend_size_back(
        option,
        rd_enc,
        rn_enc,
    )?;
    let rm_index = encdec_reg_index_back(rm_enc)?;
    let rm = Reg { size: rm_size, index: rm_index };
    let rn = encdec_reg_back(rn_enc, Size::X)?;
    let rd = encdec_reg_back(rd_enc, Size::X)?;
    let asm = SubAddsubExt { rd: rd, rn: rn, rm: rm, extend: extend, amount: amount };
    Some(asm)
}

proof fn lemma_encdec_sub_addsub_ext_64_decode_encode_round_trip(enc: EncSubAddsubExt)
    ensures
        spec_encdec_sub_addsub_ext_64_back(enc) matches Some(asm)
            ==> spec_encdec_sub_addsub_ext_64_fwd(asm) == Some(enc),
{
}

} // verus!
