//! Trait definitions for verified bidirectional mappings.
use vstd::prelude::*;

use crate::WellFormed;

verus! {

/// A specification-level bidirectional mapping between two types.
///
/// The ends of the mapping are associated `Left` and `Right` types with
/// functions forward and backward between them.  Mapping functions may be
/// partial, returning `Option` types.  Mappings also do not have to be perfect
/// bijections, but they can define preferred subsets on which round-trip
/// properties can hold.
pub trait SpecMapping: Sized {
    type Left: WellFormed;

    type Right: WellFormed;

    spec fn spec_forward(l: Self::Left) -> Option<Self::Right>;

    spec fn spec_back(r: Self::Right) -> Option<Self::Left>;

    open spec fn preferred_left(l: Self::Left) -> bool {
        true
    }

    open spec fn preferred_right(r: Self::Right) -> bool {
        true
    }
}

/// Reports whether a left value is canonical (well-formed and preferred).
pub open spec fn canon_left<M: SpecMapping>(l: M::Left) -> bool {
    // A free generic function unfolds where the mapping is known only through a
    // type parameter; a provided trait body stays opaque there.
    l.wf() && M::preferred_left(l)
}

/// Reports whether a right value is canonical (well-formed and preferred).
pub open spec fn canon_right<M: SpecMapping>(r: M::Right) -> bool {
    r.wf() && M::preferred_right(r)
}

/// Executable implementation of a bidirectional mapping, proved equivalent to
/// the specification-level mapping.
pub trait Mapping: SpecMapping {
    fn forward(l: Self::Left) -> Option<Self::Right>
        returns
            Self::spec_forward(l),
    ;

    fn back(r: Self::Right) -> Option<Self::Left>
        returns
            Self::spec_back(r),
    ;
}

/// A canonical left value round-trips forward and back to itself.
pub trait RoundTripLeft: SpecMapping {
    proof fn round_trip_left(l: Self::Left)
        requires
            canon_left::<Self>(l),
        ensures
            Self::spec_forward(l) matches Some(r) ==> Self::spec_back(r) == Some(l),
    ;
}

/// A canonical right value round-trips back and forward to itself.
pub trait RoundTripRight: SpecMapping {
    proof fn round_trip_right(r: Self::Right)
        requires
            canon_right::<Self>(r),
        ensures
            Self::spec_back(r) matches Some(l) ==> Self::spec_forward(l) == Some(r),
    ;
}

/// A well-formed left value lands on a canonical right value.
pub trait LandsRight: SpecMapping {
    proof fn lands_right(l: Self::Left)
        requires
            l.wf(),
        ensures
            Self::spec_forward(l) matches Some(r) ==> canon_right::<Self>(r),
    ;
}

/// A well-formed right value lands on a canonical left value.
pub trait LandsLeft: SpecMapping {
    proof fn lands_left(r: Self::Right)
        requires
            r.wf(),
        ensures
            Self::spec_back(r) matches Some(l) ==> canon_left::<Self>(l),
    ;
}

/// Forward is total on well-formed left values.
pub trait TotalForward: SpecMapping {
    proof fn total_forward(l: Self::Left)
        requires
            l.wf(),
        ensures
            Self::spec_forward(l) is Some,
    ;
}

/// Back is total on well-formed right values.
pub trait TotalBackward: SpecMapping {
    proof fn total_backward(r: Self::Right)
        requires
            r.wf(),
        ensures
            Self::spec_back(r) is Some,
    ;
}

/// A mapping that is a bijection on its canonical values.
///
/// A blanket implementation covers any mapping with all four properties.
pub trait CanonicalBijection: RoundTripLeft + RoundTripRight + LandsLeft + LandsRight {

}

impl<M: RoundTripLeft + RoundTripRight + LandsLeft + LandsRight> CanonicalBijection for M {

}

} // verus!
