//! Tests of the specifications derived for each encoding.
use vstd::arithmetic::power2::lemma2_to64;
use vstd::prelude::*;

use crate::encodings::add_64_addsub_shift::ADD_64_addsub_shift;
use crate::encodings::b_only_branch_imm::B_only_branch_imm;
use crate::encodings::b_only_condbranch::B_only_condbranch;
use crate::encodings::ldr_64_ldst_pos::LDR_64_ldst_pos;
use crate::encodings::str_64_ldst_pos::STR_64_ldst_pos;
use crate::execution::{Execution, Outcome};
use crate::machine::Machine;
use aslstd::bits::Bits;

verus! {

/// Expected behavior of the `B_only_branch_imm` instruction.
///
/// Branches to its own address plus the immediate read as signed and scaled
/// by the width of an instruction, and sets `branch_taken`.
spec fn expected_b_only_branch_imm(state: Machine, imm26: Bits<26>) -> Execution {
    let target = state.pc.add_int(imm26.sint() * 4);
    Execution {
        state: Machine { pc: target, branch_taken: true, ..state },
        outcome: Outcome::Retired,
    }
}

/// The derived branch computes a relative target from a scaled offset.
proof fn test_b_only_branch_imm(state: Machine, imm26: Bits<26>) {
    lemma2_to64();
    assert(Bits::<28>::concat::<26, 2>(imm26, Bits::<2>::new(0)).sint() == imm26.sint() * 4);
    assert(imm26.wf() ==> B_only_branch_imm(state, imm26) == expected_b_only_branch_imm(
        state,
        imm26,
    ));
}

/// A conditional branch on `EQ` sets `branch_taken` exactly when the zero flag
/// is set.
proof fn test_b_only_condbranch_branch_taken(state: Machine, imm19: Bits<19>)
    requires
        !state.branch_taken,
{
    lemma2_to64();
    let cond_eq = Bits::<4>::new(0);
    let exec = B_only_condbranch(state, imm19, cond_eq);
    assert(exec.state.branch_taken == (state.pstate.z == Bits::<1>::new(1)));
}

/// A non-branching instruction such as addition does not set `branch_taken`.
proof fn test_add_64_addsub_shift_branch_taken(
    state: Machine,
    shift: Bits<2>,
    rm: Bits<5>,
    imm6: Bits<6>,
    rn: Bits<5>,
    rd: Bits<5>,
)
    requires
        rd.wf(),
        !state.branch_taken,
{
    lemma2_to64();
    let exec = ADD_64_addsub_shift(state, shift, rm, imm6, rn, rd);
    assert(!exec.state.branch_taken);
}

/// Expected behavior of the `LDR_64_ldst_pos` instruction, for a base register
/// other than the stack pointer.
///
/// Loads the 64 bits at the base register plus the immediate scaled by eight.
spec fn expected_ldr_64_ldst_pos_xn(state: Machine, imm12: Bits<12>, n: nat, t: nat) -> Execution {
    let address = state.x::<64>(n).add_int((imm12.uint() * 8) as int);
    Execution {
        state: state.set_x::<64>(t, state.memory.read::<64>(address)),
        outcome: Outcome::Retired,
    }
}

/// The derived load writes the register with memory at the scaled offset.
proof fn test_ldr_64_ldst_pos_xn(state: Machine, imm12: Bits<12>, rn: Bits<5>, rt: Bits<5>)
    requires
        imm12.wf(),
        rn.wf(),
        rt.wf(),
        rn.uint() != 31,
{
    lemma2_to64();
    assert(LDR_64_ldst_pos(state, imm12, rn, rt) == expected_ldr_64_ldst_pos_xn(
        state,
        imm12,
        rn.uint(),
        rt.uint(),
    ));
}

/// Expected behavior of the `STR_64_ldst_pos` instruction, for a base register
/// other than the stack pointer.
///
/// Stores a register at the base register plus the immediate scaled by eight.
spec fn expected_str_64_ldst_pos_xn(state: Machine, imm12: Bits<12>, n: nat, t: nat) -> Execution {
    let address = state.x::<64>(n).add_int((imm12.uint() * 8) as int);
    let memory = state.memory.write::<64>(address, state.x::<64>(t));
    Execution { state: Machine { memory, ..state }, outcome: Outcome::Retired }
}

/// The derived store writes the register to memory at the scaled offset.
proof fn test_str_64_ldst_pos_xn(state: Machine, imm12: Bits<12>, rn: Bits<5>, rt: Bits<5>)
    requires
        imm12.wf(),
        rn.wf(),
        rt.wf(),
        rn.uint() != 31,
{
    lemma2_to64();
    assert(STR_64_ldst_pos(state, imm12, rn, rt) == expected_str_64_ldst_pos_xn(
        state,
        imm12,
        rn.uint(),
        rt.uint(),
    ));
}

} // verus!
