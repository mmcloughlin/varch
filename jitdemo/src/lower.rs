//! Lowering a BPF instruction to AArch64.
use vstd::prelude::*;

use alloc::{vec, vec::Vec};

use crate::semantics::AccessSize;
use aarch64_asm::{
    Inst as Aarch64Inst,
    types::{
        Add64AddsubShift, AddsubShift, BOnlyBranchImm, Gpr, GprSp, Ldr32LdstPos, Ldr64LdstPos,
        Ldrb32LdstPos, Ldrh32LdstPos, Ldur32LdstUnscaled, Ldur64LdstUnscaled, Ldurb32LdstUnscaled,
        Ldurh32LdstUnscaled, Madd64aDp3src, Movk64Movewide, Movn64Movewide, Movz64Movewide,
        Ret64rBranchReg, Str32LdstPos, Str64LdstPos, Strb32LdstPos, Strh32LdstPos,
        Stur32LdstUnscaled, Stur64LdstUnscaled, Sturb32LdstUnscaled, Sturh32LdstUnscaled,
    },
};
use bpf_asm::{
    Inst as BpfInst,
    types::{AddXAlu64, MulXAlu64, Reg},
};
use prim::{
    BaseType, ScaledU8InU8, ScaledU16InU16, SignedI16InU16, SignedI32InU32, b5, b6, b12, b16,
};

#[cfg(verus_keep_ghost)]
use {crate::machine::num_regs, aarch64_sem::machine::num_gprs, bidir::WellFormed};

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

/// The AArch64 register a BPF register holding a base address is embedded in.
pub open spec fn embed_base_addr_reg(r: Reg) -> GprSp
    recommends
        r.wf(),
{
    GprSp { index: embed_reg(r).index }
}

/// Lower a register operand holding a base address to AArch64.
pub fn lower_base_addr_reg(r: &Reg) -> Option<GprSp>
    returns
        Some(embed_base_addr_reg(*r)),
{
    Some(GprSp { index: b5::new(r.index.value())? })
}

/// The AArch64 register a lowering holds an intermediate value in.
///
/// It is outside the BPF register embedding
/// ([`lemma_scratch_reg_outside_embedding`]). AAPCS64 names x16 an
/// intra-procedure-call scratch register that a function need not preserve.
pub open spec fn spec_scratch_reg() -> Gpr {
    Gpr { index: b5::spec_from_bits(16) }
}

/// The scratch register, as an operand.
fn scratch_reg() -> Option<Gpr>
    returns
        Some(spec_scratch_reg()),
{
    Some(Gpr { index: b5::new(16)? })
}

/// The scratch register is a general-purpose register outside the BPF register
/// embedding.
pub proof fn lemma_scratch_reg_outside_embedding()
    ensures
        spec_scratch_reg().index@ < num_gprs(),
        forall|n: nat| n < num_regs() ==> embed_reg_num(n) != spec_scratch_reg().index@ as nat,
{
    broadcast use prim::group_umax_lemmas;

}

/// The AArch64 instruction `{ADD, X, ALU64}` lowers to.
pub open spec fn spec_lower_add(x: AddXAlu64) -> Aarch64Inst {
    Aarch64Inst::Add64AddsubShift(
        Add64AddsubShift {
            xd: embed_reg(x.dst),
            xn: embed_reg(x.dst),
            xm: embed_reg(x.src),
            shift: AddsubShift::Lsl,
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
                shift: AddsubShift::Lsl,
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
                xa: Gpr::ZR,
            },
        ),
    )
}

/// The shift a move-wide instruction places its halfword at.
pub open spec fn spec_halfword_shift(s: u8) -> ScaledU8InU8<16, 3> {
    ScaledU8InU8::spec_new(s).unwrap()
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
            Movz64Movewide { xd, imm: b16::new(lo)?, shift: ScaledU8InU8::new(0)? },
        )
    } else {
        Aarch64Inst::Movn64Movewide(
            Movn64Movewide { xd, imm: b16::new(!lo)?, shift: ScaledU8InU8::new(0)? },
        )
    };

    // Place the high halfword over it.
    let movk = Aarch64Inst::Movk64Movewide(
        Movk64Movewide { xd, imm: b16::new(hi)?, shift: ScaledU8InU8::new(16)? },
    );
    Some(vec![base, movk])
}

/// The AArch64 instruction an `LDX` of `size` lowers to.
///
/// The scaled form, whose unsigned offset is scaled by the size, takes an
/// offset from 0 to 4095 times the size in steps of the size. The unscaled
/// form takes any other from -256 to 255. Any other offset lowers to nothing.
#[verifier::opaque]
pub open spec fn spec_lower_ldx(size: AccessSize, dst: Reg, src: Reg, offset: i16) -> Option<
    Aarch64Inst,
> {
    let t = embed_reg(dst);
    let n = embed_base_addr_reg(src);
    let scaled = if offset >= 0 {
        spec_scaled_load(size, t, n, offset as u16)
    } else {
        None
    };
    match scaled {
        Some(a) => Some(a),
        None => spec_unscaled_load(size, t, n, offset),
    }
}

/// Lower an `LDX` of `size` to AArch64.
fn lower_ldx(size: AccessSize, dst: Reg, src: Reg, offset: i16) -> Option<Aarch64Inst>
    returns
        spec_lower_ldx(size, dst, src, offset),
{
    reveal(spec_lower_ldx);
    let t = lower_reg(&dst)?;
    let n = lower_base_addr_reg(&src)?;

    // The scaled form takes a non-negative multiple of the size.
    let scaled = if offset >= 0 {
        #[expect(clippy::cast_sign_loss, reason = "the offset is non-negative")]
        let unsigned = offset as u16;
        scaled_load(size, t, n, unsigned)
    } else {
        None
    };

    // Failing that, the unscaled form takes any offset from -256 to 255.
    match scaled {
        Some(a) => Some(a),
        None => unscaled_load(size, t, n, offset),
    }
}

/// The load of `size` with a scaled immediate offset, where that form takes the
/// offset.
pub open spec fn spec_scaled_load(size: AccessSize, t: Gpr, n: GprSp, offset: u16) -> Option<
    Aarch64Inst,
> {
    match size {
        AccessSize::W => match ScaledU16InU16::<4, 4095>::spec_new(offset) {
            Some(pimm) => Some(Aarch64Inst::Ldr32LdstPos(Ldr32LdstPos { wt: t, xn: n, pimm })),
            None => None,
        },
        AccessSize::H => match ScaledU16InU16::<2, 4095>::spec_new(offset) {
            Some(pimm) => Some(Aarch64Inst::Ldrh32LdstPos(Ldrh32LdstPos { wt: t, xn: n, pimm })),
            None => None,
        },
        AccessSize::B => match b12::spec_new(offset) {
            Some(pimm) => Some(Aarch64Inst::Ldrb32LdstPos(Ldrb32LdstPos { wt: t, xn: n, pimm })),
            None => None,
        },
        AccessSize::DW => match ScaledU16InU16::<8, 4095>::spec_new(offset) {
            Some(pimm) => Some(Aarch64Inst::Ldr64LdstPos(Ldr64LdstPos { xt: t, xn: n, pimm })),
            None => None,
        },
    }
}

/// Build the load of `size` with a scaled immediate offset.
fn scaled_load(size: AccessSize, t: Gpr, n: GprSp, offset: u16) -> Option<Aarch64Inst>
    returns
        spec_scaled_load(size, t, n, offset),
{
    match size {
        AccessSize::W => {
            let pimm = ScaledU16InU16::<4, 4095>::new(offset)?;
            Some(Aarch64Inst::Ldr32LdstPos(Ldr32LdstPos { wt: t, xn: n, pimm }))
        },
        AccessSize::H => {
            let pimm = ScaledU16InU16::<2, 4095>::new(offset)?;
            Some(Aarch64Inst::Ldrh32LdstPos(Ldrh32LdstPos { wt: t, xn: n, pimm }))
        },
        AccessSize::B => {
            let pimm = b12::new(offset)?;
            Some(Aarch64Inst::Ldrb32LdstPos(Ldrb32LdstPos { wt: t, xn: n, pimm }))
        },
        AccessSize::DW => {
            let pimm = ScaledU16InU16::<8, 4095>::new(offset)?;
            Some(Aarch64Inst::Ldr64LdstPos(Ldr64LdstPos { xt: t, xn: n, pimm }))
        },
    }
}

/// The load of `size` with an unscaled immediate offset, where that form takes
/// the offset.
pub open spec fn spec_unscaled_load(size: AccessSize, t: Gpr, n: GprSp, offset: i16) -> Option<
    Aarch64Inst,
> {
    match SignedI16InU16::<1, 511>::spec_new(offset) {
        Some(simm) => Some(
            match size {
                AccessSize::W => Aarch64Inst::Ldur32LdstUnscaled(
                    Ldur32LdstUnscaled { wt: t, xn: n, simm },
                ),
                AccessSize::H => Aarch64Inst::Ldurh32LdstUnscaled(
                    Ldurh32LdstUnscaled { wt: t, xn: n, simm },
                ),
                AccessSize::B => Aarch64Inst::Ldurb32LdstUnscaled(
                    Ldurb32LdstUnscaled { wt: t, xn: n, simm },
                ),
                AccessSize::DW => Aarch64Inst::Ldur64LdstUnscaled(
                    Ldur64LdstUnscaled { xt: t, xn: n, simm },
                ),
            },
        ),
        None => None,
    }
}

/// Build the load of `size` with an unscaled immediate offset.
fn unscaled_load(size: AccessSize, t: Gpr, n: GprSp, offset: i16) -> Option<Aarch64Inst>
    returns
        spec_unscaled_load(size, t, n, offset),
{
    let simm = SignedI16InU16::<1, 511>::new(offset)?;
    Some(
        match size {
            AccessSize::W => Aarch64Inst::Ldur32LdstUnscaled(
                Ldur32LdstUnscaled { wt: t, xn: n, simm },
            ),
            AccessSize::H => Aarch64Inst::Ldurh32LdstUnscaled(
                Ldurh32LdstUnscaled { wt: t, xn: n, simm },
            ),
            AccessSize::B => Aarch64Inst::Ldurb32LdstUnscaled(
                Ldurb32LdstUnscaled { wt: t, xn: n, simm },
            ),
            AccessSize::DW => Aarch64Inst::Ldur64LdstUnscaled(
                Ldur64LdstUnscaled { xt: t, xn: n, simm },
            ),
        },
    )
}

/// The AArch64 instruction an `STX` of `size` lowers to.
#[verifier::opaque]
pub open spec fn spec_lower_stx(size: AccessSize, dst: Reg, src: Reg, offset: i16) -> Option<
    Aarch64Inst,
> {
    spec_store(size, embed_reg(src), embed_base_addr_reg(dst), offset)
}

/// Lower an `STX` of `size` to AArch64.
fn lower_stx(size: AccessSize, dst: Reg, src: Reg, offset: i16) -> Option<Aarch64Inst>
    returns
        spec_lower_stx(size, dst, src, offset),
{
    reveal(spec_lower_stx);
    store(size, lower_reg(&src)?, lower_base_addr_reg(&dst)?, offset)
}

/// The AArch64 instructions an `ST` of `size` lowers to.
///
/// A64 has no store of an immediate, so the immediate is materialized in the
/// scratch register and stored from there.
#[verifier::opaque]
pub open spec fn spec_lower_st(size: AccessSize, dst: Reg, offset: i16, imm: u32) -> Option<
    Seq<Aarch64Inst>,
> {
    let t = spec_scratch_reg();
    match spec_store(size, t, embed_base_addr_reg(dst), offset) {
        Some(a) => Some(spec_materialize_const(t, imm) + seq![a]),
        None => None,
    }
}

/// Lower an `ST` of `size` to AArch64.
fn lower_st(size: AccessSize, dst: Reg, offset: i16, imm: u32) -> (r: Option<Vec<Aarch64Inst>>)
    ensures
        spec_lower_st(size, dst, offset, imm) == match r {
            Some(lowered) => Some(lowered@),
            None => None,
        },
{
    reveal(spec_lower_st);
    let t = scratch_reg()?;
    let a = store(size, t, lower_base_addr_reg(&dst)?, offset)?;
    let mut insts = materialize_const(t, imm)?;
    insts.push(a);
    Some(insts)
}

/// The AArch64 instruction that stores `size` from `t` at `n` plus `offset`.
///
/// The scaled form, whose unsigned offset is scaled by the size, takes an
/// offset from 0 to 4095 times the size in steps of the size. The unscaled
/// form takes any other from -256 to 255. Any other offset lowers to nothing.
#[verifier::opaque]
pub open spec fn spec_store(size: AccessSize, t: Gpr, n: GprSp, offset: i16) -> Option<
    Aarch64Inst,
> {
    let scaled = if offset >= 0 {
        spec_scaled_store(size, t, n, offset as u16)
    } else {
        None
    };
    match scaled {
        Some(a) => Some(a),
        None => spec_unscaled_store(size, t, n, offset),
    }
}

/// Build the store of `size` from `t` at `n` plus `offset`.
fn store(size: AccessSize, t: Gpr, n: GprSp, offset: i16) -> Option<Aarch64Inst>
    returns
        spec_store(size, t, n, offset),
{
    reveal(spec_store);

    // The scaled form takes a non-negative multiple of the size.
    let scaled = if offset >= 0 {
        #[expect(clippy::cast_sign_loss, reason = "the offset is non-negative")]
        let unsigned = offset as u16;
        scaled_store(size, t, n, unsigned)
    } else {
        None
    };

    // Failing that, the unscaled form takes any offset from -256 to 255.
    match scaled {
        Some(a) => Some(a),
        None => unscaled_store(size, t, n, offset),
    }
}

/// The store of `size` with a scaled immediate offset, where that form takes the
/// offset.
pub open spec fn spec_scaled_store(size: AccessSize, t: Gpr, n: GprSp, offset: u16) -> Option<
    Aarch64Inst,
> {
    match size {
        AccessSize::W => match ScaledU16InU16::<4, 4095>::spec_new(offset) {
            Some(pimm) => Some(Aarch64Inst::Str32LdstPos(Str32LdstPos { wt: t, xn: n, pimm })),
            None => None,
        },
        AccessSize::H => match ScaledU16InU16::<2, 4095>::spec_new(offset) {
            Some(pimm) => Some(Aarch64Inst::Strh32LdstPos(Strh32LdstPos { wt: t, xn: n, pimm })),
            None => None,
        },
        AccessSize::B => match b12::spec_new(offset) {
            Some(pimm) => Some(Aarch64Inst::Strb32LdstPos(Strb32LdstPos { wt: t, xn: n, pimm })),
            None => None,
        },
        AccessSize::DW => match ScaledU16InU16::<8, 4095>::spec_new(offset) {
            Some(pimm) => Some(Aarch64Inst::Str64LdstPos(Str64LdstPos { xt: t, xn: n, pimm })),
            None => None,
        },
    }
}

/// Build the store of `size` with a scaled immediate offset.
fn scaled_store(size: AccessSize, t: Gpr, n: GprSp, offset: u16) -> Option<Aarch64Inst>
    returns
        spec_scaled_store(size, t, n, offset),
{
    match size {
        AccessSize::W => {
            let pimm = ScaledU16InU16::<4, 4095>::new(offset)?;
            Some(Aarch64Inst::Str32LdstPos(Str32LdstPos { wt: t, xn: n, pimm }))
        },
        AccessSize::H => {
            let pimm = ScaledU16InU16::<2, 4095>::new(offset)?;
            Some(Aarch64Inst::Strh32LdstPos(Strh32LdstPos { wt: t, xn: n, pimm }))
        },
        AccessSize::B => {
            let pimm = b12::new(offset)?;
            Some(Aarch64Inst::Strb32LdstPos(Strb32LdstPos { wt: t, xn: n, pimm }))
        },
        AccessSize::DW => {
            let pimm = ScaledU16InU16::<8, 4095>::new(offset)?;
            Some(Aarch64Inst::Str64LdstPos(Str64LdstPos { xt: t, xn: n, pimm }))
        },
    }
}

/// The store of `size` with an unscaled immediate offset, where that form takes
/// the offset.
pub open spec fn spec_unscaled_store(size: AccessSize, t: Gpr, n: GprSp, offset: i16) -> Option<
    Aarch64Inst,
> {
    match SignedI16InU16::<1, 511>::spec_new(offset) {
        Some(simm) => Some(
            match size {
                AccessSize::W => Aarch64Inst::Stur32LdstUnscaled(
                    Stur32LdstUnscaled { wt: t, xn: n, simm },
                ),
                AccessSize::H => Aarch64Inst::Sturh32LdstUnscaled(
                    Sturh32LdstUnscaled { wt: t, xn: n, simm },
                ),
                AccessSize::B => Aarch64Inst::Sturb32LdstUnscaled(
                    Sturb32LdstUnscaled { wt: t, xn: n, simm },
                ),
                AccessSize::DW => Aarch64Inst::Stur64LdstUnscaled(
                    Stur64LdstUnscaled { xt: t, xn: n, simm },
                ),
            },
        ),
        None => None,
    }
}

/// Build the store of `size` with an unscaled immediate offset.
fn unscaled_store(size: AccessSize, t: Gpr, n: GprSp, offset: i16) -> Option<Aarch64Inst>
    returns
        spec_unscaled_store(size, t, n, offset),
{
    let simm = SignedI16InU16::<1, 511>::new(offset)?;
    Some(
        match size {
            AccessSize::W => Aarch64Inst::Stur32LdstUnscaled(
                Stur32LdstUnscaled { wt: t, xn: n, simm },
            ),
            AccessSize::H => Aarch64Inst::Sturh32LdstUnscaled(
                Sturh32LdstUnscaled { wt: t, xn: n, simm },
            ),
            AccessSize::B => Aarch64Inst::Sturb32LdstUnscaled(
                Sturb32LdstUnscaled { wt: t, xn: n, simm },
            ),
            AccessSize::DW => Aarch64Inst::Stur64LdstUnscaled(
                Stur64LdstUnscaled { xt: t, xn: n, simm },
            ),
        },
    )
}

/// `B`'s label operand: the target's offset from the branch, in bytes, a
/// multiple of four within 128 MiB either way.
pub type BranchLabel = SignedI32InU32<4, 67108863>;

/// The label operand of a branch from word `from` to word `to`.
///
/// Returns `None` where the target is out of the label's reach.
#[verifier::allow_in_spec]
pub fn branch_label(from: i64, to: i64) -> Option<BranchLabel>
    returns
        BranchLabel::spec_from_int(4 * (to - from)),
{
    let bytes = to.checked_sub(from)?.checked_mul(4)?;
    let Ok(bytes) = i32::try_from(bytes) else {
        return None;
    };
    BranchLabel::new(bytes)
}

/// Where instruction `k`'s compiled code starts, in words, where it has an
/// entry in `starts`.
pub open spec fn spec_start(starts: Seq<usize>, k: int) -> Option<i64> {
    if 0 <= k < starts.len() && starts[k] <= i64::MAX {
        Some(starts[k] as i64)
    } else {
        None
    }
}

/// Where instruction `k`'s compiled code starts, in words, where it has an
/// entry in `starts`.
fn start(starts: &[usize], k: usize) -> Option<i64>
    returns
        spec_start(starts@, k as int),
{
    let entry = *starts.get(k)?;
    let Ok(entry) = i64::try_from(entry) else {
        return None;
    };
    Some(entry)
}

/// The AArch64 instruction `goto +off` at `pc` lowers to: `B` to where the
/// target's compiled code starts.
///
/// The compiled code layout is given by `starts`. Entry `k` is where
/// instruction `k`'s compiled code starts, in words. Returns `None` where the
/// target has no entry or is out of `B`'s reach.
pub open spec fn spec_lower_goto(starts: Seq<usize>, pc: int, off: int) -> Option<Aarch64Inst> {
    match spec_start(starts, pc + 1) {
        Some(end) => match spec_start(starts, pc + 1 + off) {
            Some(target) => match branch_label((end - 1) as i64, target) {
                Some(label) => Some(Aarch64Inst::BOnlyBranchImm(BOnlyBranchImm { label })),
                None => None,
            },
            None => None,
        },
        None => None,
    }
}

/// Lower `goto +off` at `pc` to AArch64.
fn lower_goto(starts: &[usize], pc: usize, off: i16) -> Option<Aarch64Inst>
    returns
        spec_lower_goto(starts@, pc as int, off as int),
{
    proof {
        // An index past a `usize` has no entry, since the table's length fits one.
        assert(starts@.len() == starts.len());
    }

    // The branch is the last word of the instruction's compiled code.
    let next = pc.checked_add(1)?;
    let branch = start(starts, next)? - 1;

    // The target is the first word of the instruction `off` past the next.
    let target = start(starts, next.checked_add_signed(isize::from(off))?)?;

    let label = branch_label(branch, target)?;
    Some(Aarch64Inst::BOnlyBranchImm(BOnlyBranchImm { label }))
}

/// The AArch64 instruction `exit` lowers to: `RET` through the link register.
#[verifier::allow_in_spec]
pub fn lower_exit() -> Aarch64Inst
    returns
        Aarch64Inst::Ret64rBranchReg(Ret64rBranchReg { xn: Gpr::spec_lr() }),
{
    Aarch64Inst::Ret64rBranchReg(Ret64rBranchReg { xn: Gpr::LR })
}

/// The AArch64 instructions the BPF instruction `i` at `pc` lowers to.
///
/// The compiled code layout is given by `starts`. Entry `k` is where
/// instruction `k`'s compiled code starts, in words. Returns `None` where the
/// compiler does not cover the instruction. The simulation theorem is stated
/// over this lowering, and [`lower`] computes it.
#[verifier::opaque]
pub open spec fn spec_lower(i: BpfInst, starts: Seq<usize>, pc: int) -> Option<Seq<Aarch64Inst>> {
    match i {
        BpfInst::JaKJmp(x) => match spec_lower_goto(starts, pc, x.offset@ as int) {
            Some(a) => Some(seq![a]),
            None => None,
        },
        BpfInst::ExitKJmp(_) => Some(seq![lower_exit()]),
        // Any other instruction is straight-line.
        _ => spec_lower_straight(i),
    }
}

/// The AArch64 instructions a straight-line BPF instruction lowers to.
///
/// A straight-line instruction is one that falls through to the next. Returns
/// `None` where the compiler does not cover the instruction.
#[verifier::opaque]
pub open spec fn spec_lower_straight(i: BpfInst) -> Option<Seq<Aarch64Inst>> {
    match i {
        BpfInst::AddXAlu64(x) => Some(seq![spec_lower_add(x)]),
        BpfInst::MulXAlu64(x) => Some(seq![spec_lower_mul(x)]),
        BpfInst::MovKAlu64(x) => Some(spec_materialize_const(embed_reg(x.dst), x.imm@)),
        BpfInst::MemDwLdx(x) => match spec_lower_ldx(AccessSize::DW, x.dst, x.src, x.offset@) {
            Some(a) => Some(seq![a]),
            None => None,
        },
        BpfInst::MemDwStx(x) => match spec_lower_stx(AccessSize::DW, x.dst, x.src, x.offset@) {
            Some(a) => Some(seq![a]),
            None => None,
        },
        BpfInst::MemDwSt(x) => spec_lower_st(AccessSize::DW, x.dst, x.offset@, x.imm@),
        BpfInst::MemWLdx(x) => match spec_lower_ldx(AccessSize::W, x.dst, x.src, x.offset@) {
            Some(a) => Some(seq![a]),
            None => None,
        },
        BpfInst::MemWStx(x) => match spec_lower_stx(AccessSize::W, x.dst, x.src, x.offset@) {
            Some(a) => Some(seq![a]),
            None => None,
        },
        BpfInst::MemWSt(x) => spec_lower_st(AccessSize::W, x.dst, x.offset@, x.imm@),
        BpfInst::MemHLdx(x) => match spec_lower_ldx(AccessSize::H, x.dst, x.src, x.offset@) {
            Some(a) => Some(seq![a]),
            None => None,
        },
        BpfInst::MemHStx(x) => match spec_lower_stx(AccessSize::H, x.dst, x.src, x.offset@) {
            Some(a) => Some(seq![a]),
            None => None,
        },
        BpfInst::MemHSt(x) => spec_lower_st(AccessSize::H, x.dst, x.offset@, x.imm@),
        BpfInst::MemBLdx(x) => match spec_lower_ldx(AccessSize::B, x.dst, x.src, x.offset@) {
            Some(a) => Some(seq![a]),
            None => None,
        },
        BpfInst::MemBStx(x) => match spec_lower_stx(AccessSize::B, x.dst, x.src, x.offset@) {
            Some(a) => Some(seq![a]),
            None => None,
        },
        BpfInst::MemBSt(x) => spec_lower_st(AccessSize::B, x.dst, x.offset@, x.imm@),
        _ => None,
    }
}

/// Lower the BPF instruction `i` at `pc` to AArch64.
///
/// The compiled code layout is given by `starts`. Entry `k` is where
/// instruction `k`'s compiled code starts, in words. Returns instructions with
/// the same effect as the BPF instruction under the state embedding, or `None`
/// where the compiler does not cover it.
pub fn lower(i: &BpfInst, starts: &[usize], pc: usize) -> (r: Option<Vec<Aarch64Inst>>)
    ensures
        spec_lower(*i, starts@, pc as int) == match r {
            Some(lowered) => Some(lowered@),
            None => None,
        },
{
    reveal(spec_lower);
    reveal(spec_lower_straight);
    match i {
        BpfInst::JaKJmp(x) => Some(vec![lower_goto(starts, pc, x.offset.value())?]),
        BpfInst::ExitKJmp(_) => Some(vec![lower_exit()]),
        BpfInst::AddXAlu64(x) => Some(vec![lower_add(*x)?]),
        BpfInst::MulXAlu64(x) => Some(vec![lower_mul(*x)?]),
        BpfInst::MovKAlu64(x) => materialize_const(lower_reg(&x.dst)?, x.imm.value()),
        BpfInst::MemDwLdx(x) => Some(
            vec![lower_ldx(AccessSize::DW, x.dst, x.src, x.offset.value())?],
        ),
        BpfInst::MemDwStx(x) => Some(
            vec![lower_stx(AccessSize::DW, x.dst, x.src, x.offset.value())?],
        ),
        BpfInst::MemDwSt(x) => lower_st(AccessSize::DW, x.dst, x.offset.value(), x.imm.value()),
        BpfInst::MemWLdx(x) => Some(
            vec![lower_ldx(AccessSize::W, x.dst, x.src, x.offset.value())?],
        ),
        BpfInst::MemWStx(x) => Some(
            vec![lower_stx(AccessSize::W, x.dst, x.src, x.offset.value())?],
        ),
        BpfInst::MemWSt(x) => lower_st(AccessSize::W, x.dst, x.offset.value(), x.imm.value()),
        BpfInst::MemHLdx(x) => Some(
            vec![lower_ldx(AccessSize::H, x.dst, x.src, x.offset.value())?],
        ),
        BpfInst::MemHStx(x) => Some(
            vec![lower_stx(AccessSize::H, x.dst, x.src, x.offset.value())?],
        ),
        BpfInst::MemHSt(x) => lower_st(AccessSize::H, x.dst, x.offset.value(), x.imm.value()),
        BpfInst::MemBLdx(x) => Some(
            vec![lower_ldx(AccessSize::B, x.dst, x.src, x.offset.value())?],
        ),
        BpfInst::MemBStx(x) => Some(
            vec![lower_stx(AccessSize::B, x.dst, x.src, x.offset.value())?],
        ),
        BpfInst::MemBSt(x) => lower_st(AccessSize::B, x.dst, x.offset.value(), x.imm.value()),
        _ => None,
    }
}

} // verus!
