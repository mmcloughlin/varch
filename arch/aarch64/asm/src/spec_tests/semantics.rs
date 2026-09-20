//! Tests of the specification attached to an encoding.
use aarch64_sem::bits::Bits;
use aarch64_sem::execution::{Execution, Outcome};
use aarch64_sem::machine::Machine;
use aarch64_sem::semantics::Semantics;
use bidir::SpecMapping;
use vstd::prelude::*;

use crate::encodings::madd_64a_dp_3src::EncdecMadd64aDp3src;
use crate::operands::EncdecGpr;
use crate::types::Madd64aDp3src;

verus! {

/// Expected behavior of the `MADD_64A_dp_3src` instruction.
///
/// Computes `X(xa) + X(xn) * X(xm)` and writes to `X(xd)`.
spec fn expected_madd_64a_dp_3src(asm: Madd64aDp3src, state: Machine) -> Execution {
    let addend = state.x::<64>(asm.xa.index@ as nat).uint();
    let multiplicand = state.x::<64>(asm.xn.index@ as nat).uint();
    let multiplier = state.x::<64>(asm.xm.index@ as nat).uint();
    let result = Bits::<64>::int_slice::<0>((addend + multiplicand * multiplier) as int);
    Execution { state: state.set_x::<64>(asm.xd.index@ as nat, result), outcome: Outcome::Retired }
}

/// Test that the generated semantics for the `MADD_64A_dp_3src` instruction
/// matches our expectation.
proof fn test_madd_64a_dp_3src(asm: Madd64aDp3src, state: Machine) {
    reveal(<EncdecMadd64aDp3src as SpecMapping>::spec_forward);
    reveal(<EncdecGpr as SpecMapping>::spec_forward);
    assert(EncdecMadd64aDp3src::spec_forward(asm) matches Some(enc) ==> enc.execute(state)
        == expected_madd_64a_dp_3src(asm, state));
}

} // verus!
