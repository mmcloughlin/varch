//! Tests of the specifications derived for each encoding.
use vstd::arithmetic::power2::lemma2_to64;
use vstd::prelude::*;

use crate::encodings::b_only_branch_imm::B_only_branch_imm;
use crate::execution::{Execution, Outcome};
use crate::machine::Machine;
use aslstd::bits::Bits;

verus! {

/// Expected behavior of the `B_only_branch_imm` instruction.
///
/// Branches to its own address plus the immediate read as signed and scaled
/// by the width of an instruction.
spec fn expected_b_only_branch_imm(state: Machine, imm26: Bits<26>) -> Execution {
    let target = state.pc.add_int(imm26.sint() * 4);
    Execution { state: Machine { pc: target, ..state }, outcome: Outcome::Retired }
}

/// The derived branch computes a relative target from a scaled offset.
proof fn test_b_only_branch_imm(state: Machine, imm26: Bits<26>) {
    lemma2_to64();
    assert(imm26.wf() ==> B_only_branch_imm(state, imm26) == expected_b_only_branch_imm(
        state,
        imm26,
    ));
}

} // verus!
