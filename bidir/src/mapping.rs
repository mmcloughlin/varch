//! Symmetric bidirectional mappings and the laws they may claim.
//!
//! A mapping relates a left type to a right type, in both directions, and is
//! itself a type with the two ends as associated types. Each end names its
//! preferred values. The round-trip laws hold over the canonical values - those
//! both well-formed and preferred - so a mapping whose directions are not
//! inverse on the whole types is still a bijection on the canonical ones.
use vstd::prelude::*;

use crate::WellFormed;

verus! {

/// A specification-level bidirectional mapping between two types.
///
/// Each end may describe its preferred values: the representative amongst a
/// subset of values that all map to the same value on the opposite side.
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

/// A canonical left value: well-formed and preferred by the mapping.
///
/// Canonicity is relative to the mapping, since a type that is an end of
/// several mappings can be canonical under one and not another.
pub open spec fn canon_left<M: SpecMapping>(l: M::Left) -> bool {
    // A free generic function unfolds where the mapping is known only through a
    // type parameter; a provided trait body stays opaque there.
    l.wf() && M::preferred_left(l)
}

/// A canonical right value: well-formed and preferred by the mapping.
pub open spec fn canon_right<M: SpecMapping>(r: M::Right) -> bool {
    r.wf() && M::preferred_right(r)
}

/// An executable bidirectional mapping, proved to agree with its
/// specification.
pub trait Mapping: SpecMapping {
    fn forward(l: Self::Left) -> (r: Option<Self::Right>)
        returns
            Self::spec_forward(l),
    ;

    fn back(r: Self::Right) -> (l: Option<Self::Left>)
        returns
            Self::spec_back(r),
    ;
}

/// Left round-trip law: forward then back recovers a canonical left value.
pub trait RoundTripLeft: SpecMapping {
    proof fn round_trip_left(l: Self::Left)
        requires
            canon_left::<Self>(l),
        ensures
            Self::spec_forward(l) matches Some(r) ==> Self::spec_back(r) == Some(l),
    ;
}

/// Right round-trip law: back then forward recovers a canonical right value.
pub trait RoundTripRight: SpecMapping {
    proof fn round_trip_right(r: Self::Right)
        requires
            canon_right::<Self>(r),
        ensures
            Self::spec_back(r) matches Some(l) ==> Self::spec_forward(l) == Some(r),
    ;
}

/// Forward maps a well-formed left to a canonical right.
///
/// One obligation covers both well-formedness preservation and landing on a
/// preferred value.
pub trait LandsRight: SpecMapping {
    proof fn lands_right(l: Self::Left)
        requires
            l.wf(),
        ensures
            Self::spec_forward(l) matches Some(r) ==> canon_right::<Self>(r),
    ;
}

/// Back maps a well-formed right to a canonical left.
///
/// The mirror of `LandsRight`.
pub trait LandsLeft: SpecMapping {
    proof fn lands_left(r: Self::Right)
        requires
            r.wf(),
        ensures
            Self::spec_back(r) matches Some(l) ==> canon_left::<Self>(l),
    ;
}

/// Forward is total on well-formed inputs.
///
/// Not every mapping succeeds in the forward direction; this marks the ones
/// that always do.
pub trait TotalForward: SpecMapping {
    proof fn total_forward(l: Self::Left)
        requires
            l.wf(),
        ensures
            Self::spec_forward(l) is Some,
    ;
}

/// Back is total on well-formed inputs.
///
/// The mirror of `TotalForward`, and a separate claim: totality is directional
/// rather than a relation on both ends, so a mapping may hold either without
/// the other.
pub trait TotalBackward: SpecMapping {
    proof fn total_backward(r: Self::Right)
        requires
            r.wf(),
        ensures
            Self::spec_back(r) is Some,
    ;
}

/// A partial bijection between the canonical values of the two ends.
///
/// The four laws together: each direction recovers what the other produced, and
/// each lands inside the set the other reads from. A mapping claiming all four
/// has this without implementing it.
pub trait CanonicalBijection: RoundTripLeft + RoundTripRight + LandsLeft + LandsRight {

}

impl<M: RoundTripLeft + RoundTripRight + LandsLeft + LandsRight> CanonicalBijection for M {

}

} // verus!
