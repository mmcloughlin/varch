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
pub enum ShiftType {
    LSL,
    LSR,
    ASR,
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

spec fn spec_encdec_shift_type_fwd(shift_type: ShiftType) -> Option<u8> {
    match match shift_type {
        ShiftType::LSL => Some(0b00),
        ShiftType::LSR => Some(0b01),
        ShiftType::ASR => Some(0b10),
        _ => None,
    } {
        Some(shift) => { Some(shift) },
        _ => None,
    }
}

exec fn encdec_shift_type_fwd(shift_type: ShiftType) -> Option<u8>
    returns
        spec_encdec_shift_type_fwd(shift_type),
{
    let shift = match shift_type {
        ShiftType::LSL => Some(0b00),
        ShiftType::LSR => Some(0b01),
        ShiftType::ASR => Some(0b10),
        _ => None,
    }?;
    Some(shift)
}

spec fn spec_encdec_shift_type_back(shift: u8) -> Option<ShiftType> {
    match match shift {
        0b00 => Some(ShiftType::LSL),
        0b01 => Some(ShiftType::LSR),
        0b10 => Some(ShiftType::ASR),
        _ => None,
    } {
        Some(shift_type) => { Some(shift_type) },
        _ => None,
    }
}

exec fn encdec_shift_type_back(shift: u8) -> Option<ShiftType>
    returns
        spec_encdec_shift_type_back(shift),
{
    let shift_type = match shift {
        0b00 => Some(ShiftType::LSL),
        0b01 => Some(ShiftType::LSR),
        0b10 => Some(ShiftType::ASR),
        _ => None,
    }?;
    Some(shift_type)
}

proof fn lemma_encdec_shift_type_decode_encode_round_trip(shift: u8)
    ensures
        spec_encdec_shift_type_back(shift) matches Some(shift_type) ==> spec_encdec_shift_type_fwd(
            shift_type,
        ) == Some(shift),
{
}

#[derive(Debug, PartialEq, Eq)]
pub struct AddAddsubShift {
    pub rd: Reg,
    pub rn: Reg,
    pub rm: Reg,
    pub shift_type: ShiftType,
    pub amount: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub struct EncAddAddsubShift {
    pub shift: u8,
    pub rm: u8,
    pub imm6: u8,
    pub rn: u8,
    pub rd: u8,
}

spec fn spec_encdec_add_addsub_shift_64_fwd(asm: AddAddsubShift) -> Option<EncAddAddsubShift> {
    let AddAddsubShift { rd: rd, rn: rn, rm: rm, shift_type: shift_type, amount: amount } = asm;
    match spec_encdec_reg_fwd(rd) {
        Some(rd_enc) => {
            match spec_encdec_reg_fwd(rn) {
                Some(rn_enc) => {
                    match spec_encdec_reg_fwd(rm) {
                        Some(rm_enc) => {
                            match spec_encdec_shift_type_fwd(shift_type) {
                                Some(shift) => {
                                    let enc = EncAddAddsubShift {
                                        shift: shift,
                                        rm: rm_enc,
                                        imm6: amount,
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

exec fn encdec_add_addsub_shift_64_fwd(asm: AddAddsubShift) -> Option<EncAddAddsubShift>
    returns
        spec_encdec_add_addsub_shift_64_fwd(asm),
{
    let AddAddsubShift { rd: rd, rn: rn, rm: rm, shift_type: shift_type, amount: amount } = asm;
    let rd_enc = encdec_reg_fwd(rd)?;
    let rn_enc = encdec_reg_fwd(rn)?;
    let rm_enc = encdec_reg_fwd(rm)?;
    let shift = encdec_shift_type_fwd(shift_type)?;
    let enc = EncAddAddsubShift { shift: shift, rm: rm_enc, imm6: amount, rn: rn_enc, rd: rd_enc };
    Some(enc)
}

spec fn spec_encdec_add_addsub_shift_64_back(enc: EncAddAddsubShift) -> Option<AddAddsubShift> {
    let EncAddAddsubShift { shift: shift, rm: rm_enc, imm6: amount, rn: rn_enc, rd: rd_enc } = enc;
    match spec_encdec_shift_type_back(shift) {
        Some(shift_type) => {
            match spec_encdec_reg_back(rm_enc, Size::X) {
                Some(rm) => {
                    match spec_encdec_reg_back(rn_enc, Size::X) {
                        Some(rn) => {
                            match spec_encdec_reg_back(rd_enc, Size::X) {
                                Some(rd) => {
                                    let asm = AddAddsubShift {
                                        rd: rd,
                                        rn: rn,
                                        rm: rm,
                                        shift_type: shift_type,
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

exec fn encdec_add_addsub_shift_64_back(enc: EncAddAddsubShift) -> Option<AddAddsubShift>
    returns
        spec_encdec_add_addsub_shift_64_back(enc),
{
    let EncAddAddsubShift { shift: shift, rm: rm_enc, imm6: amount, rn: rn_enc, rd: rd_enc } = enc;
    let shift_type = encdec_shift_type_back(shift)?;
    let rm = encdec_reg_back(rm_enc, Size::X)?;
    let rn = encdec_reg_back(rn_enc, Size::X)?;
    let rd = encdec_reg_back(rd_enc, Size::X)?;
    let asm = AddAddsubShift { rd: rd, rn: rn, rm: rm, shift_type: shift_type, amount: amount };
    Some(asm)
}

proof fn lemma_encdec_add_addsub_shift_64_decode_encode_round_trip(enc: EncAddAddsubShift)
    ensures
        spec_encdec_add_addsub_shift_64_back(enc) matches Some(asm)
            ==> spec_encdec_add_addsub_shift_64_fwd(asm) == Some(enc),
{
}

} // verus!
