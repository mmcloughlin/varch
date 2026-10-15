//! Properties that facilitate proofs about the derived semantics.
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use crate::{
    encodings::{
        b_only_branch_imm::B_only_branch_imm, ldr_32_ldst_pos::LDR_32_ldst_pos,
        ldr_64_ldst_pos::LDR_64_ldst_pos, ldrb_32_ldst_pos::LDRB_32_ldst_pos,
        ldrh_32_ldst_pos::LDRH_32_ldst_pos, ldur_32_ldst_unscaled::LDUR_32_ldst_unscaled,
        ldur_64_ldst_unscaled::LDUR_64_ldst_unscaled,
        ldurb_32_ldst_unscaled::LDURB_32_ldst_unscaled,
        ldurh_32_ldst_unscaled::LDURH_32_ldst_unscaled, movk_64_movewide::MOVK_64_movewide,
        movn_64_movewide::MOVN_64_movewide, movz_64_movewide::MOVZ_64_movewide,
        str_32_ldst_pos::STR_32_ldst_pos, str_64_ldst_pos::STR_64_ldst_pos,
        strb_32_ldst_pos::STRB_32_ldst_pos, strh_32_ldst_pos::STRH_32_ldst_pos,
        stur_32_ldst_unscaled::STUR_32_ldst_unscaled, stur_64_ldst_unscaled::STUR_64_ldst_unscaled,
        sturb_32_ldst_unscaled::STURB_32_ldst_unscaled,
        sturh_32_ldst_unscaled::STURH_32_ldst_unscaled,
    },
    execution::Execution,
    machine::Machine,
};
#[cfg(verus_keep_ghost)]
use aslstd::bits::Bits;
#[cfg(verus_keep_ghost)]
use vstd::arithmetic::power2::lemma2_to64;

verus! {

/// `MOVZ_64_movewide`, stated with bitwise operations on `u64`.
///
/// Writes the immediate shifted to its halfword, with zeros elsewhere.
pub open spec fn movz_64_movewide_bitwise(
    state: Machine,
    hw: Bits<2>,
    imm16: Bits<16>,
    rd: Bits<5>,
) -> Execution {
    let d = rd.uint();
    let pos = (16 * hw.x) as u64;
    let result = (imm16.x as u64) << pos;
    Execution::retired(state.set_x(d, Bits::<64>::new(result as nat)))
}

/// `MOVZ_64_movewide` equals [`movz_64_movewide_bitwise`].
pub proof fn lemma_movz_64_movewide_bitwise(
    state: Machine,
    hw: Bits<2>,
    imm16: Bits<16>,
    rd: Bits<5>,
)
    requires
        hw.wf(),
        imm16.wf(),
    ensures
        MOVZ_64_movewide(state, hw, imm16, rd) == movz_64_movewide_bitwise(state, hw, imm16, rd),
{
    lemma2_to64();
    lemma_halfword_placed(imm16, 16 * hw.x);
}

/// `MOVN_64_movewide`, stated with bitwise operations on `u64`.
///
/// Writes the complement of the immediate shifted to its halfword.
pub open spec fn movn_64_movewide_bitwise(
    state: Machine,
    hw: Bits<2>,
    imm16: Bits<16>,
    rd: Bits<5>,
) -> Execution {
    let d = rd.uint();
    let pos = (16 * hw.x) as u64;
    let result = !((imm16.x as u64) << pos);
    Execution::retired(state.set_x(d, Bits::<64>::new(result as nat)))
}

/// `MOVN_64_movewide` equals [`movn_64_movewide_bitwise`].
pub proof fn lemma_movn_64_movewide_bitwise(
    state: Machine,
    hw: Bits<2>,
    imm16: Bits<16>,
    rd: Bits<5>,
)
    requires
        hw.wf(),
        imm16.wf(),
    ensures
        MOVN_64_movewide(state, hw, imm16, rd) == movn_64_movewide_bitwise(state, hw, imm16, rd),
{
    lemma2_to64();
    lemma_halfword_placed(imm16, 16 * hw.x);
    Bits::<64>::new(((imm16.x as u64) << ((16 * hw.x) as u64)) as nat).lemma_not_u64();
}

/// `MOVK_64_movewide`, stated with bitwise operations on `u64`.
///
/// Writes the immediate shifted to its halfword, and keeps the register's
/// other bits.
pub open spec fn movk_64_movewide_bitwise(
    state: Machine,
    hw: Bits<2>,
    imm16: Bits<16>,
    rd: Bits<5>,
) -> Execution {
    let d = rd.uint();
    let pos = (16 * hw.x) as u64;
    let prev = state.x::<64>(d).x as u64;
    let result = (prev & !(0xffffu64 << pos)) | ((imm16.x as u64) << pos);
    Execution::retired(state.set_x(d, Bits::<64>::new(result as nat)))
}

/// `MOVK_64_movewide` equals [`movk_64_movewide_bitwise`].
pub proof fn lemma_movk_64_movewide_bitwise(
    state: Machine,
    hw: Bits<2>,
    imm16: Bits<16>,
    rd: Bits<5>,
)
    requires
        hw.wf(),
        imm16.wf(),
    ensures
        MOVK_64_movewide(state, hw, imm16, rd) == movk_64_movewide_bitwise(state, hw, imm16, rd),
{
    lemma2_to64();
    lemma_halfword_placed(imm16, 16 * hw.x);
    let ones = Bits::<64>::new(65535);
    ones.lemma_lsl_u64(16 * hw.x);
    ones.lsl(16 * hw.x).lemma_not_u64();
}

/// A load of `W` bits at the base register `n` plus `offset`, zero extended
/// into register `t`.
pub open spec fn load<const W: u64>(state: Machine, n: nat, offset: int, t: nat) -> Execution {
    let address = state.x_sp::<64>(n).add_int(offset);
    Execution::retired(state.set_x(t, state.memory.read::<W>(address).zero_extend::<64>()))
}

/// `LDR_64_ldst_pos` is a [`load`] at the immediate scaled by eight.
pub proof fn lemma_ldr_64_ldst_pos_load(state: Machine, imm12: Bits<12>, rn: Bits<5>, rt: Bits<5>)
    requires
        imm12.wf(),
    ensures
        LDR_64_ldst_pos(state, imm12, rn, rt) == load::<64>(
            state,
            rn.uint(),
            (imm12.uint() * 8) as int,
            rt.uint(),
        ),
{
    lemma2_to64();
}

/// `LDUR_64_ldst_unscaled` is a [`load`] at the signed immediate.
pub proof fn lemma_ldur_64_ldst_unscaled_load(
    state: Machine,
    imm9: Bits<9>,
    rn: Bits<5>,
    rt: Bits<5>,
)
    ensures
        LDUR_64_ldst_unscaled(state, imm9, rn, rt) == load::<64>(
            state,
            rn.uint(),
            imm9.sint(),
            rt.uint(),
        ),
{
    lemma2_to64();
    state.x_sp::<64>(rn.uint()).lemma_add_sign_extend(imm9);
}

/// `LDR_32_ldst_pos` is a [`load`] at the immediate scaled by four.
pub proof fn lemma_ldr_32_ldst_pos_load(state: Machine, imm12: Bits<12>, rn: Bits<5>, rt: Bits<5>)
    requires
        imm12.wf(),
    ensures
        LDR_32_ldst_pos(state, imm12, rn, rt) == load::<32>(
            state,
            rn.uint(),
            (imm12.uint() * 4) as int,
            rt.uint(),
        ),
{
    lemma2_to64();
}

/// `LDUR_32_ldst_unscaled` is a [`load`] at the signed immediate.
pub proof fn lemma_ldur_32_ldst_unscaled_load(
    state: Machine,
    imm9: Bits<9>,
    rn: Bits<5>,
    rt: Bits<5>,
)
    ensures
        LDUR_32_ldst_unscaled(state, imm9, rn, rt) == load::<32>(
            state,
            rn.uint(),
            imm9.sint(),
            rt.uint(),
        ),
{
    lemma2_to64();
    state.x_sp::<64>(rn.uint()).lemma_add_sign_extend(imm9);
}

/// `LDRH_32_ldst_pos` is a [`load`] at the immediate scaled by two.
pub proof fn lemma_ldrh_32_ldst_pos_load(state: Machine, imm12: Bits<12>, rn: Bits<5>, rt: Bits<5>)
    requires
        imm12.wf(),
    ensures
        LDRH_32_ldst_pos(state, imm12, rn, rt) == load::<16>(
            state,
            rn.uint(),
            (imm12.uint() * 2) as int,
            rt.uint(),
        ),
{
    lemma2_to64();
}

/// `LDURH_32_ldst_unscaled` is a [`load`] at the signed immediate.
pub proof fn lemma_ldurh_32_ldst_unscaled_load(
    state: Machine,
    imm9: Bits<9>,
    rn: Bits<5>,
    rt: Bits<5>,
)
    ensures
        LDURH_32_ldst_unscaled(state, imm9, rn, rt) == load::<16>(
            state,
            rn.uint(),
            imm9.sint(),
            rt.uint(),
        ),
{
    lemma2_to64();
    state.x_sp::<64>(rn.uint()).lemma_add_sign_extend(imm9);
}

/// `LDRB_32_ldst_pos` is a [`load`] at the immediate.
pub proof fn lemma_ldrb_32_ldst_pos_load(state: Machine, imm12: Bits<12>, rn: Bits<5>, rt: Bits<5>)
    requires
        imm12.wf(),
    ensures
        LDRB_32_ldst_pos(state, imm12, rn, rt) == load::<8>(
            state,
            rn.uint(),
            imm12.uint() as int,
            rt.uint(),
        ),
{
    lemma2_to64();
}

/// `LDURB_32_ldst_unscaled` is a [`load`] at the signed immediate.
pub proof fn lemma_ldurb_32_ldst_unscaled_load(
    state: Machine,
    imm9: Bits<9>,
    rn: Bits<5>,
    rt: Bits<5>,
)
    ensures
        LDURB_32_ldst_unscaled(state, imm9, rn, rt) == load::<8>(
            state,
            rn.uint(),
            imm9.sint(),
            rt.uint(),
        ),
{
    lemma2_to64();
    state.x_sp::<64>(rn.uint()).lemma_add_sign_extend(imm9);
}

/// A store of the low `W` bits of register `t` at the base register `n` plus
/// `offset`.
pub open spec fn store<const W: u64>(state: Machine, n: nat, offset: int, t: nat) -> Execution {
    let address = state.x_sp::<64>(n).add_int(offset);
    Execution::retired(
        Machine { memory: state.memory.write::<W>(address, state.x::<W>(t)), ..state },
    )
}

/// `STR_64_ldst_pos` is a [`store`] at the immediate scaled by eight.
pub proof fn lemma_str_64_ldst_pos_store(state: Machine, imm12: Bits<12>, rn: Bits<5>, rt: Bits<5>)
    requires
        imm12.wf(),
    ensures
        STR_64_ldst_pos(state, imm12, rn, rt) == store::<64>(
            state,
            rn.uint(),
            (imm12.uint() * 8) as int,
            rt.uint(),
        ),
{
    lemma2_to64();
}

/// `STUR_64_ldst_unscaled` is a [`store`] at the signed immediate.
pub proof fn lemma_stur_64_ldst_unscaled_store(
    state: Machine,
    imm9: Bits<9>,
    rn: Bits<5>,
    rt: Bits<5>,
)
    ensures
        STUR_64_ldst_unscaled(state, imm9, rn, rt) == store::<64>(
            state,
            rn.uint(),
            imm9.sint(),
            rt.uint(),
        ),
{
    lemma2_to64();
    state.x_sp::<64>(rn.uint()).lemma_add_sign_extend(imm9);
}

/// `STR_32_ldst_pos` is a [`store`] at the immediate scaled by four.
pub proof fn lemma_str_32_ldst_pos_store(state: Machine, imm12: Bits<12>, rn: Bits<5>, rt: Bits<5>)
    requires
        imm12.wf(),
    ensures
        STR_32_ldst_pos(state, imm12, rn, rt) == store::<32>(
            state,
            rn.uint(),
            (imm12.uint() * 4) as int,
            rt.uint(),
        ),
{
    lemma2_to64();
}

/// `STUR_32_ldst_unscaled` is a [`store`] at the signed immediate.
pub proof fn lemma_stur_32_ldst_unscaled_store(
    state: Machine,
    imm9: Bits<9>,
    rn: Bits<5>,
    rt: Bits<5>,
)
    ensures
        STUR_32_ldst_unscaled(state, imm9, rn, rt) == store::<32>(
            state,
            rn.uint(),
            imm9.sint(),
            rt.uint(),
        ),
{
    lemma2_to64();
    state.x_sp::<64>(rn.uint()).lemma_add_sign_extend(imm9);
}

/// `STRH_32_ldst_pos` is a [`store`] at the immediate scaled by two.
pub proof fn lemma_strh_32_ldst_pos_store(state: Machine, imm12: Bits<12>, rn: Bits<5>, rt: Bits<5>)
    requires
        imm12.wf(),
    ensures
        STRH_32_ldst_pos(state, imm12, rn, rt) == store::<16>(
            state,
            rn.uint(),
            (imm12.uint() * 2) as int,
            rt.uint(),
        ),
{
    lemma2_to64();
}

/// `STURH_32_ldst_unscaled` is a [`store`] at the signed immediate.
pub proof fn lemma_sturh_32_ldst_unscaled_store(
    state: Machine,
    imm9: Bits<9>,
    rn: Bits<5>,
    rt: Bits<5>,
)
    ensures
        STURH_32_ldst_unscaled(state, imm9, rn, rt) == store::<16>(
            state,
            rn.uint(),
            imm9.sint(),
            rt.uint(),
        ),
{
    lemma2_to64();
    state.x_sp::<64>(rn.uint()).lemma_add_sign_extend(imm9);
}

/// `STRB_32_ldst_pos` is a [`store`] at the immediate.
pub proof fn lemma_strb_32_ldst_pos_store(state: Machine, imm12: Bits<12>, rn: Bits<5>, rt: Bits<5>)
    requires
        imm12.wf(),
    ensures
        STRB_32_ldst_pos(state, imm12, rn, rt) == store::<8>(
            state,
            rn.uint(),
            imm12.uint() as int,
            rt.uint(),
        ),
{
    lemma2_to64();
}

/// `STURB_32_ldst_unscaled` is a [`store`] at the signed immediate.
pub proof fn lemma_sturb_32_ldst_unscaled_store(
    state: Machine,
    imm9: Bits<9>,
    rn: Bits<5>,
    rt: Bits<5>,
)
    ensures
        STURB_32_ldst_unscaled(state, imm9, rn, rt) == store::<8>(
            state,
            rn.uint(),
            imm9.sint(),
            rt.uint(),
        ),
{
    lemma2_to64();
    state.x_sp::<64>(rn.uint()).lemma_add_sign_extend(imm9);
}

/// `B_only_branch_imm` branches to its own address plus the signed immediate
/// scaled by four.
pub proof fn lemma_b_only_branch_imm_branch(state: Machine, imm26: Bits<26>)
    ensures
        B_only_branch_imm(state, imm26) == Execution::retired(
            Machine { branch_taken: true, pc: state.pc.add_int(imm26.sint() * 4), ..state },
        ),
{
    lemma2_to64();
    Bits::<28>::lemma_concat_zeros_sint::<26, 2>(imm26);
    state.pc.lemma_add_sign_extend(Bits::<28>::concat::<26, 2>(imm26, Bits::<2>::new(0)));
}

/// A halfword placed at a shift is the halfword shifted left.
proof fn lemma_halfword_placed(imm16: Bits<16>, s: nat)
    requires
        imm16.wf(),
        s < 64,
    ensures
        Bits::<64>::concat::<48, 16>(Bits::<48>::new(0), imm16).lsl(s) == Bits::<64>::new(
            ((imm16.x as u64) << (s as u64)) as nat,
        ),
{
    lemma2_to64();
    Bits::<48>::lemma_zeros_wf();
    Bits::<64>::lemma_concat_u64::<48, 16>(Bits::<48>::new(0), imm16);
    let i = imm16.x as u64;
    assert((0u64 << 16u64) | i == i) by (bit_vector);
    Bits::<64>::new(imm16.x).lemma_lsl_u64(s);
}

} // verus!
