//! Lowering a BPF instruction to AArch64.
use vstd::prelude::*;

use aarch64_asm::types::{Add64AddsubShift, AddAddsubShiftOp, Gpr, Madd64aDp3src};
use bpf_asm::{Inst, types::Reg};
use prim::{b5, b6};

#[cfg(verus_keep_ghost)]
use {
    aarch64_asm::encoding::Embedding,
    aarch64_asm::encodings::{
        add_64_addsub_shift::EncdecAdd64AddsubShift, madd_64a_dp_3src::EncdecMadd64aDp3src,
    },
    aarch64_asm::operands::{EncdecAddAddsubShiftOp, EncdecGpr},
    bidir::{SpecMapping, WellFormed},
    bpf_asm::types::{AddXAlu64, MulXAlu64},
};

verus! {

/// The AArch64 register number a BPF register number is embedded in.
///
/// BPF has fewer registers than the target, so we can use a fixed assignment.
/// The AAPCS64 calling convention makes x0 through x10 caller-saved, so leaf
/// functions are free to use them.
pub open spec fn embed_reg_num(n: nat) -> nat {
    n
}

/// The AArch64 register a BPF register is embedded in.
pub open spec fn embed_reg(r: Reg) -> Gpr
    recommends
        r.wf(),
{
    Gpr { index: b5::spec_from_bits(embed_reg_num(r.index@ as nat) as u8) }
}

/// Lower a register operand to AArch64.
pub fn lower_reg(r: &Reg) -> Option<Gpr>
    returns
        Some(embed_reg(*r)),
{
    Some(Gpr { index: b5::new(r.index.value())? })
}

/// The AArch64 instruction a BPF instruction lowers to.
///
/// Nothing where the compiler does not cover the instruction. The simulation
/// theorem is stated over this lowering, and [`lower`] computes it.
pub open spec fn spec_lower(i: Inst) -> Option<aarch64_asm::Inst> {
    match i {
        Inst::AddXAlu64(x) => Some(
            aarch64_asm::Inst::Add64AddsubShift(
                Add64AddsubShift {
                    xd: embed_reg(x.dst),
                    xn: embed_reg(x.dst),
                    xm: embed_reg(x.src),
                    shift: AddAddsubShiftOp::Lsl,
                    amount: b6::spec_from_bits(0),
                },
            ),
        ),
        Inst::MulXAlu64(x) => Some(
            aarch64_asm::Inst::Madd64aDp3src(
                Madd64aDp3src {
                    xd: embed_reg(x.dst),
                    xn: embed_reg(x.dst),
                    xm: embed_reg(x.src),
                    xa: Gpr::spec_zr(),
                },
            ),
        ),
        _ => None,
    }
}

/// Lower a single instruction to AArch64.
///
/// Returns an instruction with the same effect as the BPF instruction under the
/// state embedding, or nothing where the compiler does not cover it.
pub fn lower(i: &Inst) -> Option<aarch64_asm::Inst>
    returns
        spec_lower(*i),
{
    match i {
        Inst::AddXAlu64(x) => {
            Some(
                aarch64_asm::Inst::Add64AddsubShift(
                    Add64AddsubShift {
                        xd: lower_reg(&x.dst)?,
                        xn: lower_reg(&x.dst)?,
                        xm: lower_reg(&x.src)?,
                        shift: AddAddsubShiftOp::Lsl,
                        amount: b6::new(0)?,
                    },
                ),
            )
        },
        Inst::MulXAlu64(x) => {
            Some(
                aarch64_asm::Inst::Madd64aDp3src(
                    Madd64aDp3src {
                        xd: lower_reg(&x.dst)?,
                        xn: lower_reg(&x.dst)?,
                        xm: lower_reg(&x.src)?,
                        xa: Gpr::zr()?,
                    },
                ),
            )
        },
        _ => None,
    }
}

#[cfg(verus_keep_ghost)]
mod spec_tests {
    use super::*;

    /// `r0 += r1` compiles to `add x0, x0, x1`.
    proof fn test_word_add() {
        broadcast use prim::group_umax_lemmas;

        reveal(<EncdecAdd64AddsubShift as SpecMapping>::spec_forward);
        reveal(<EncdecAddAddsubShiftOp as SpecMapping>::spec_forward);
        reveal(<EncdecGpr as SpecMapping>::spec_forward);
        reveal(<Embedding as SpecMapping>::spec_forward);

        let i = Inst::AddXAlu64(AddXAlu64 { dst: Reg::spec_r0(), src: Reg::spec_r1() });
        assert(0x8b00_0000u32 | (0u32 << 22) | (1u32 << 16) | (0u32 << 10) | (0u32 << 5) | (0u32
            << 0) == 0x8b01_0000u32) by (bit_vector);
        assert(spec_lower(i) matches Some(a) && a.spec_encode() == Some(0x8b01_0000u32));
    }

    /// `r0 *= r1` compiles to `mul x0, x0, x1`.
    ///
    /// `MUL` is an alias for a multiply-add with the zero register as addend,
    /// which is the encoding the lowering names.
    proof fn test_word_mul() {
        broadcast use prim::group_umax_lemmas;

        reveal(<EncdecMadd64aDp3src as SpecMapping>::spec_forward);
        reveal(<EncdecGpr as SpecMapping>::spec_forward);
        reveal(<Embedding as SpecMapping>::spec_forward);

        let i = Inst::MulXAlu64(MulXAlu64 { dst: Reg::spec_r0(), src: Reg::spec_r1() });
        assert(0x9b00_0000u32 | (1u32 << 16) | (31u32 << 10) | (0u32 << 5) | (0u32 << 0)
            == 0x9b01_7c00u32) by (bit_vector);
        assert(spec_lower(i) matches Some(a) && a.spec_encode() == Some(0x9b01_7c00u32));
    }

}

} // verus!
