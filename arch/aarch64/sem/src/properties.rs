//! Properties that facilitate proofs about the derived semantics.
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use crate::{
    encodings::{
        movk_64_movewide::MOVK_64_movewide, movn_64_movewide::MOVN_64_movewide,
        movz_64_movewide::MOVZ_64_movewide,
    },
    execution::Execution,
    machine::Machine,
};
#[cfg(verus_keep_ghost)]
use aslstd::bits::Bits;

verus! {

#[cfg(verus_keep_ghost)]
use vstd::arithmetic::power2::lemma2_to64;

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
