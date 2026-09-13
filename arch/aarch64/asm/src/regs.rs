//! Register operands.
use vstd::prelude::*;

use crate::types::Gpr;
use prim::b5;

verus! {

impl Gpr {
    /// The zero register (`ZR`).
    ///
    /// Index 31 reads as zero in a `Gpr` field, whatever the operand's width.
    /// See [`GprSp`](crate::types::GprSp) for the form that treats index 31 as
    /// the stack pointer (`SP`).
    pub open spec fn spec_zr() -> Gpr {
        Gpr { index: b5::spec_from_bits(31) }
    }

    /// The zero register (`ZR`).
    pub fn zr() -> Option<Gpr>
        returns
            Some(Gpr::spec_zr()),
    {
        Some(Gpr { index: b5::new(31)? })
    }
}

#[cfg(verus_keep_ghost)]
mod spec_tests {
    use bidir::WellFormed;
    use super::*;

    proof fn test_zr() {
        broadcast use prim::group_umax_lemmas;

        assert(Gpr::spec_zr().index@ == 31);
        assert(Gpr::spec_zr().wf());
    }

}

} // verus!
