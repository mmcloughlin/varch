//! Trait vocabulary for verified bidirectional mappings.
#![no_std]
#![forbid(unsafe_code)]

pub mod rev;
pub mod then;

use vstd::prelude::*;

verus! {

/// Marks the well-formed values of a type. By default, all values are
/// well-formed.
///
/// The well-formed property should typically coincide with the type's
/// invariant.  Implementations are recommended to specify a
/// `#[verifier::type_invariant]` that delegates to the `wf()` method.
pub trait WellFormed: Sized {
    open spec fn wf(self) -> bool {
        true
    }
}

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

/// A mapping with an executable implementation that is a bijection on its
/// canonical values.
///
/// Captures the entire contract of a verified mapping under one trait. A
/// blanket implementation covers any executable mapping with all four
/// properties.
pub trait ExecutableCanonicalBijection:
    Mapping + RoundTripLeft + RoundTripRight + LandsLeft + LandsRight + CanonicalBijection {

}

impl<M: Mapping + CanonicalBijection> ExecutableCanonicalBijection for M {

}

/// Check at compile time that `M` is an [`ExecutableCanonicalBijection`] from
/// `L` to `R`.
#[verifier::allow_in_spec]
pub const fn assert_bijection<M: ExecutableCanonicalBijection<Left = L, Right = R>, L, R>()
    returns
        (),
{
}

/// Check at compile time that `M` is [`TotalForward`].
#[verifier::allow_in_spec]
pub const fn assert_total_forward<M: TotalForward>()
    returns
        (),
{
}

/// Check at compile time that `M` is [`TotalBackward`].
#[verifier::allow_in_spec]
pub const fn assert_total_backward<M: TotalBackward>()
    returns
        (),
{
}

} // verus!
/// Implement `WellFormed` for a tuple, given its field indices and its
/// component type names in step.
macro_rules! declare_tuple_wf {
    ([$($n:tt)*], [$($A:ident)*]) => {
        verus! {

        /// A tuple is well-formed where every component is.
        impl<$($A: WellFormed),*> WellFormed for ($($A,)*) {
            open spec fn wf(self) -> bool {
                $(self.$n.wf())&&*
            }
        }

        } // verus!
    };
}

// Provide `WellFormed` implementations for tuples up to arity 12 (matching Rust
// and Verus standard library limits).
declare_tuple_wf!([0], [A0]);
declare_tuple_wf!([0 1], [A0 A1]);
declare_tuple_wf!([0 1 2], [A0 A1 A2]);
declare_tuple_wf!([0 1 2 3], [A0 A1 A2 A3]);
declare_tuple_wf!([0 1 2 3 4], [A0 A1 A2 A3 A4]);
declare_tuple_wf!([0 1 2 3 4 5], [A0 A1 A2 A3 A4 A5]);
declare_tuple_wf!([0 1 2 3 4 5 6], [A0 A1 A2 A3 A4 A5 A6]);
declare_tuple_wf!([0 1 2 3 4 5 6 7], [A0 A1 A2 A3 A4 A5 A6 A7]);
declare_tuple_wf!([0 1 2 3 4 5 6 7 8], [A0 A1 A2 A3 A4 A5 A6 A7 A8]);
declare_tuple_wf!([0 1 2 3 4 5 6 7 8 9], [A0 A1 A2 A3 A4 A5 A6 A7 A8 A9]);
declare_tuple_wf!([0 1 2 3 4 5 6 7 8 9 10], [A0 A1 A2 A3 A4 A5 A6 A7 A8 A9 A10]);
declare_tuple_wf!([0 1 2 3 4 5 6 7 8 9 10 11], [A0 A1 A2 A3 A4 A5 A6 A7 A8 A9 A10 A11]);

verus! {

#[cfg(verus_keep_ghost)]
mod spec_tests {
    use super::*;

    /// A tuple is well-formed exactly where every component is.
    proof fn test_tuple_wf<T: WellFormed>(a: T, b: T, c: T) {
        assert((a,).wf() == a.wf());
        assert((a, b).wf() == (a.wf() && b.wf()));
        assert((a, b, c).wf() == (a.wf() && b.wf() && c.wf()));
    }

}

} // verus!
