//! Lowering a BPF instruction to AArch64.
use vstd::prelude::*;

use alloc::{vec, vec::Vec};

use aarch64_asm::{
    Inst as Aarch64Inst,
    types::{
        Add64AddsubShift, AddAddsubShiftOp, Gpr, Madd64aDp3src, Movk64Movewide, Movn64Movewide,
        Movz64Movewide,
    },
};
use bpf_asm::{
    Inst as BpfInst,
    types::{AddXAlu64, MulXAlu64, Reg},
};
use prim::{ScaledU8InU8, b5, b6, b16};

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

/// The shift a move-wide instruction places its halfword at.
pub open spec fn spec_halfword_shift(s: u8) -> ScaledU8InU8<16, 3> {
    ScaledU8InU8::<16, 3>::spec_new(s).unwrap()
}

/// The AArch64 instructions that materialize the 32-bit constant `n` in `xd`.
///
/// `n` is read as signed, so `xd` holds it sign extended to 64 bits.
pub open spec fn spec_materialize_const(xd: Gpr, n: u32) -> Seq<Aarch64Inst> {
    // Split the constant into halfwords.
    let lo = (n & 0xffff) as u16;
    let hi = (n >> 16u32) as u16;

    // Place the low halfword, with the sign in every bit above it.
    //
    // `MOVZ` fills with zeros where the sign is clear, and `MOVN` of the
    // complement fills with ones where it is set.
    let base = if n >> 31u32 == 0 {
        Aarch64Inst::Movz64Movewide(
            Movz64Movewide { xd, imm: b16::spec_from_bits(lo), shift: spec_halfword_shift(0) },
        )
    } else {
        Aarch64Inst::Movn64Movewide(
            Movn64Movewide { xd, imm: b16::spec_from_bits(!lo), shift: spec_halfword_shift(0) },
        )
    };

    // Place the high halfword over it.
    seq![
        base,
        Aarch64Inst::Movk64Movewide(
            Movk64Movewide { xd, imm: b16::spec_from_bits(hi), shift: spec_halfword_shift(16) },
        ),
    ]
}

/// Materialize the 32-bit constant `n` in `xd`.
fn materialize_const(xd: Gpr, n: u32) -> (r: Option<Vec<Aarch64Inst>>)
    ensures
        r matches Some(insts) && insts@ == spec_materialize_const(xd, n),
{
    // Split the constant into halfwords.
    let lo = (n & 0xffff) as u16;
    let hi = (n >> 16u32) as u16;

    // Place the low halfword, with the sign in every bit above it.
    let base = if n >> 31u32 == 0 {
        Aarch64Inst::Movz64Movewide(
            Movz64Movewide { xd, imm: b16::new(lo)?, shift: ScaledU8InU8::<16, 3>::new(0)? },
        )
    } else {
        Aarch64Inst::Movn64Movewide(
            Movn64Movewide { xd, imm: b16::new(!lo)?, shift: ScaledU8InU8::<16, 3>::new(0)? },
        )
    };

    // Place the high halfword over it.
    let movk = Aarch64Inst::Movk64Movewide(
        Movk64Movewide { xd, imm: b16::new(hi)?, shift: ScaledU8InU8::<16, 3>::new(16)? },
    );
    Some(vec![base, movk])
}

/// The AArch64 instructions a BPF instruction lowers to.
///
/// Nothing where the compiler does not cover the instruction. The simulation
/// theorem is stated over this lowering, and [`lower`] computes it.
pub open spec fn spec_lower(i: BpfInst) -> Option<Seq<Aarch64Inst>> {
    match i {
        BpfInst::AddXAlu64(x) => Some(seq![spec_lower_add(x)]),
        BpfInst::MulXAlu64(x) => Some(seq![spec_lower_mul(x)]),
        BpfInst::MovKAlu64(x) => Some(spec_materialize_const(embed_reg(x.dst), x.imm@)),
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
        BpfInst::MovKAlu64(x) => materialize_const(lower_reg(&x.dst)?, x.imm.value()),
        _ => None,
    }
}

} // verus!
