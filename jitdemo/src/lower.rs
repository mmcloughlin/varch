//! Lowering a BPF instruction to AArch64.
use vstd::prelude::*;

use alloc::{vec, vec::Vec};

use aarch64_asm::{
    Inst as Aarch64Inst,
    types::{Add64AddsubShift, AddAddsubShiftOp, Gpr, Madd64aDp3src},
};
use bpf_asm::{
    Inst as BpfInst,
    types::{AddXAlu64, MulXAlu64, Reg},
};
use prim::{b5, b6};

#[cfg(verus_keep_ghost)]
use bidir::WellFormed;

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

/// The AArch64 instruction `{ADD, X, ALU64}` lowers to.
pub open spec fn spec_lower_add(x: AddXAlu64) -> Aarch64Inst {
    Aarch64Inst::Add64AddsubShift(
        Add64AddsubShift {
            xd: embed_reg(x.dst),
            xn: embed_reg(x.dst),
            xm: embed_reg(x.src),
            shift: AddAddsubShiftOp::Lsl,
            amount: b6::spec_from_bits(0),
        },
    )
}

/// Lower `{ADD, X, ALU64}` to AArch64.
fn lower_add(x: AddXAlu64) -> Option<Aarch64Inst>
    returns
        Some(spec_lower_add(x)),
{
    Some(
        Aarch64Inst::Add64AddsubShift(
            Add64AddsubShift {
                xd: lower_reg(&x.dst)?,
                xn: lower_reg(&x.dst)?,
                xm: lower_reg(&x.src)?,
                shift: AddAddsubShiftOp::Lsl,
                amount: b6::new(0)?,
            },
        ),
    )
}

/// The AArch64 instruction `{MUL, X, ALU64}` lowers to.
pub open spec fn spec_lower_mul(x: MulXAlu64) -> Aarch64Inst {
    // `MUL` is an alias for a multiply-add with the zero register as addend.
    Aarch64Inst::Madd64aDp3src(
        Madd64aDp3src {
            xd: embed_reg(x.dst),
            xn: embed_reg(x.dst),
            xm: embed_reg(x.src),
            xa: Gpr::spec_zr(),
        },
    )
}

/// Lower `{MUL, X, ALU64}` to AArch64.
fn lower_mul(x: MulXAlu64) -> Option<Aarch64Inst>
    returns
        Some(spec_lower_mul(x)),
{
    Some(
        Aarch64Inst::Madd64aDp3src(
            Madd64aDp3src {
                xd: lower_reg(&x.dst)?,
                xn: lower_reg(&x.dst)?,
                xm: lower_reg(&x.src)?,
                xa: Gpr::zr()?,
            },
        ),
    )
}

/// The AArch64 instructions a BPF instruction lowers to.
///
/// Nothing where the compiler does not cover the instruction. The simulation
/// theorem is stated over this lowering, and [`lower`] computes it.
pub open spec fn spec_lower(i: BpfInst) -> Option<Seq<Aarch64Inst>> {
    match i {
        BpfInst::AddXAlu64(x) => Some(seq![spec_lower_add(x)]),
        BpfInst::MulXAlu64(x) => Some(seq![spec_lower_mul(x)]),
        _ => None,
    }
}

/// Lower a single instruction to AArch64.
///
/// Returns instructions with the same effect as the BPF instruction under the
/// state embedding, or nothing where the compiler does not cover it.
pub fn lower(i: &BpfInst) -> (r: Option<Vec<Aarch64Inst>>)
    ensures
        spec_lower(*i) == match r {
            Some(lowered) => Some(lowered@),
            None => None,
        },
{
    match i {
        BpfInst::AddXAlu64(x) => Some(vec![lower_add(*x)?]),
        BpfInst::MulXAlu64(x) => Some(vec![lower_mul(*x)?]),
        _ => None,
    }
}

} // verus!
