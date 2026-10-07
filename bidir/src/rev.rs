//! A reversed mapping.
use core::marker::PhantomData;
use vstd::prelude::*;

use crate::{
    LandsLeft, LandsRight, Mapping, RoundTripLeft, RoundTripRight, SpecMapping, TotalBackward,
    TotalForward,
};

verus! {

/// The mapping `M` in reverse.
///
/// For every bidirectional property that `M` satisfies, the reversed mapping
/// `Rev<M>` satisfies the mirror.
#[derive(Debug)]
pub struct Rev<M>(PhantomData<M>);

impl<M: SpecMapping> SpecMapping for Rev<M> {
    type Left = M::Right;

    type Right = M::Left;

    open spec fn spec_forward(l: M::Right) -> Option<M::Left> {
        M::spec_back(l)
    }

    open spec fn spec_back(r: M::Left) -> Option<M::Right> {
        M::spec_forward(r)
    }

    open spec fn preferred_left(l: M::Right) -> bool {
        M::preferred_right(l)
    }

    open spec fn preferred_right(r: M::Left) -> bool {
        M::preferred_left(r)
    }
}

impl<M: Mapping> Mapping for Rev<M> {
    fn forward(l: M::Right) -> Option<M::Left> {
        M::back(l)
    }

    fn back(r: M::Left) -> Option<M::Right> {
        M::forward(r)
    }
}

impl<M: RoundTripRight> RoundTripLeft for Rev<M> {
    proof fn round_trip_left(l: M::Right) {
        M::round_trip_right(l);
    }
}

impl<M: RoundTripLeft> RoundTripRight for Rev<M> {
    proof fn round_trip_right(r: M::Left) {
        M::round_trip_left(r);
    }
}

impl<M: LandsLeft> LandsRight for Rev<M> {
    proof fn lands_right(l: M::Right) {
        M::lands_left(l);
    }
}

impl<M: LandsRight> LandsLeft for Rev<M> {
    proof fn lands_left(r: M::Left) {
        M::lands_right(r);
    }
}

impl<M: TotalBackward> TotalForward for Rev<M> {
    proof fn total_forward(l: M::Right) {
        M::total_backward(l);
    }
}

impl<M: TotalForward> TotalBackward for Rev<M> {
    proof fn total_backward(r: M::Left) {
        M::total_forward(r);
    }
}

#[cfg(verus_keep_ghost)]
mod spec_tests {
    use super::*;
    use crate::ExecutableCanonicalBijection;

    /// Static assertion that `M` satisfies every bidirectional property.
    proof fn claims_every_property<
        M: ExecutableCanonicalBijection + TotalForward + TotalBackward,
    >() {
    }

    /// The reversed mapping satisfies every property when the original mapping does.
    proof fn test_rev_properties<M: ExecutableCanonicalBijection + TotalForward + TotalBackward>() {
        claims_every_property::<Rev<M>>();
    }

}

} // verus!
