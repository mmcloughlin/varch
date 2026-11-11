//! Example type and mapping defined outside bidsl.
//!
//! Their bidsl declarations are in `ordered.bi`.
use bidir::{
    LandsLeft, LandsRight, Mapping, RoundTripLeft, RoundTripRight, SpecMapping, TotalBackward,
    WellFormed,
};
use prim::*;
use vstd::prelude::*;

verus! {

/// An ordered pair of two-bit values, low then high.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ordered {
    lo: b2,
    hi: b2,
}

impl View for Ordered {
    type V = (u8, u8);

    closed spec fn view(&self) -> (u8, u8) {
        (self.lo@, self.hi@)
    }
}

impl WellFormed for Ordered {
    open spec fn wf(self) -> bool {
        self@.0 <= self@.1 && self@.1 <= 3
    }
}

impl Ordered {
    #[verifier::type_invariant]
    closed spec fn inv(self) -> bool {
        self.wf()
    }
}

/// The mapping between two two-bit fields and the `Ordered` value they hold.
#[derive(Debug)]
pub struct EncdecOrdered;

impl SpecMapping for EncdecOrdered {
    type Left = (b2, b2);

    type Right = Ordered;

    closed spec fn spec_forward(fields: (b2, b2)) -> Option<Ordered> {
        if fields.0@ <= fields.1@ && fields.1@ <= 3 {
            Some(Ordered { lo: fields.0, hi: fields.1 })
        } else {
            None
        }
    }

    closed spec fn spec_back(o: Ordered) -> Option<(b2, b2)> {
        Some((o.lo, o.hi))
    }
}

impl Mapping for EncdecOrdered {
    fn forward(fields: (b2, b2)) -> Option<Ordered> {
        let (lo, hi) = fields;
        if lo.value() <= hi.value() {
            Some(Ordered { lo, hi })
        } else {
            None
        }
    }

    fn back(o: Ordered) -> Option<(b2, b2)> {
        Some((o.lo, o.hi))
    }
}

impl RoundTripLeft for EncdecOrdered {
    proof fn round_trip_left(fields: (b2, b2)) {
    }
}

impl RoundTripRight for EncdecOrdered {
    proof fn round_trip_right(o: Ordered) {
    }
}

impl LandsRight for EncdecOrdered {
    proof fn lands_right(fields: (b2, b2)) {
    }
}

impl LandsLeft for EncdecOrdered {
    proof fn lands_left(o: Ordered) {
    }
}

impl TotalBackward for EncdecOrdered {
    proof fn total_backward(o: Ordered) {
    }
}

} // verus!
