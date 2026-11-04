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
    pub exec const ZR: Gpr
        ensures
            Self::ZR == Self::spec_zr(),
    {
        match b5::new(31) {
            Some(index) => Gpr { index },
            None => panic!("register out of range"),
        }
    }

    /// The link register, `X30`.
    ///
    /// AAPCS64 names it the link register (`LR`). `BL` writes its return
    /// address there, and `RET` returns through it when no register is given.
    pub open spec fn spec_lr() -> Gpr {
        Gpr { index: b5::spec_from_bits(30) }
    }

    /// The link register, `X30`.
    pub exec const LR: Gpr
        ensures
            Self::LR == Self::spec_lr(),
    {
        match b5::new(30) {
            Some(index) => Gpr { index },
            None => panic!("register out of range"),
        }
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

    proof fn test_lr() {
        broadcast use prim::group_umax_lemmas;

        assert(Gpr::spec_lr().index@ == 30);
        assert(Gpr::spec_lr().wf());
    }

}

} // verus!
