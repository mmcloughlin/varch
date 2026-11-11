//! Sequential composition of two mappings through a shared middle type.
use core::marker::PhantomData;
use vstd::prelude::*;

use crate::{
    LandsLeft, LandsRight, Mapping, RoundTripLeft, RoundTripRight, SpecMapping, TotalBackward,
    TotalForward,
};

use crate::rev::Rev;

#[cfg(verus_keep_ghost)]
use crate::{canon_left, canon_right};

verus! {

/// Sequential composition of mappings `M1` and `M2` through a shared middle type.
///
/// Two mappings that satisfy every bidirectional property are not guaranteed
/// to compose to a mapping that also does. The composite's landing properties
/// also need `M2` to be [`StableAtRight`] and [`StableAtLeft`] with `M1`. For
/// example, both hold when `M2` prefers every middle value `M1` prefers.
#[derive(Debug)]
pub struct Then<M1, M2>(PhantomData<(M1, M2)>);

impl<M1: SpecMapping, M2: SpecMapping<Left = M1::Right>> SpecMapping for Then<M1, M2> {
    type Left = M1::Left;

    type Right = M2::Right;

    /// The forward mapping first applies `M1` then `M2`.
    open spec fn spec_forward(l: M1::Left) -> Option<M2::Right> {
        match M1::spec_forward(l) {
            Some(m) => M2::spec_forward(m),
            None => None,
        }
    }

    /// The backward mapping first applies `M2` then `M1`.
    open spec fn spec_back(r: M2::Right) -> Option<M1::Left> {
        match M2::spec_back(r) {
            Some(m) => M1::spec_back(m),
            None => None,
        }
    }

    /// Preferred left values are those preferred by `M1` whose middle value, if
    /// any, `M2` prefers.
    open spec fn preferred_left(l: M1::Left) -> bool {
        M1::preferred_left(l) && (M1::spec_forward(l) matches Some(m) ==> M2::preferred_left(m))
    }

    /// Preferred right values are those preferred by `M2` whose middle value, if
    /// any, `M1` prefers.
    open spec fn preferred_right(r: M2::Right) -> bool {
        M2::preferred_right(r) && (M2::spec_back(r) matches Some(m) ==> M1::preferred_right(m))
    }
}

impl<M1: Mapping, M2: Mapping<Left = M1::Right>> Mapping for Then<M1, M2> {
    #[inline]
    fn forward(l: M1::Left) -> Option<M2::Right> {
        M2::forward(M1::forward(l)?)
    }

    #[inline]
    fn back(r: M2::Right) -> Option<M1::Left> {
        M1::back(M2::back(r)?)
    }
}

/// The [`RoundTripLeft`] property for the sequential composition [`Then<M1, M2>`].
///
/// Holds when both `M1` and `M2` satisfy [`RoundTripLeft`], and `M1` produces
/// well-formed middle values (provided by [`LandsRight`]).
impl<
    M1: RoundTripLeft + LandsRight,
    M2: SpecMapping<Left = M1::Right> + RoundTripLeft,
> RoundTripLeft for Then<M1, M2> {
    proof fn round_trip_left(l: M1::Left) {
        if let Some(m) = M1::spec_forward(l) {
            M1::round_trip_left(l);
            M1::lands_right(l);
            M2::round_trip_left(m);
        }
    }
}

/// The [`RoundTripRight`] property for the sequential composition [`Then<M1, M2>`].
///
/// Holds when both `M2` and `M1` satisfy [`RoundTripRight`], and `M2` produces
/// well-formed middle values (provided by [`LandsLeft`]).
impl<
    M1: RoundTripRight,
    M2: SpecMapping<Left = M1::Right> + RoundTripRight + LandsLeft,
> RoundTripRight for Then<M1, M2> {
    proof fn round_trip_right(r: M2::Right) {
        // Prove the mirrored round-trip right property using the round-trip left
        // property of the reversed composition.
        <Then<Rev<M2>, Rev<M1>> as RoundTripLeft>::round_trip_left(r);
    }
}

/// Stability at the right for a mapping composed with `M1`.
///
/// Stability is an additional requirement for the composite's [`LandsRight`]
/// property. In the composition of `M1` and `Self`, stability at the right
/// means that for any well-formed middle value `m` preferred by `M1`, the
/// `Self` mapping will round trip `m` to a value `M1` still prefers.
pub trait StableAtRight<M1: SpecMapping>: SpecMapping<Left = M1::Right> {
    proof fn stable_at_right(m: Self::Left)
        requires
            canon_right::<M1>(m),
        ensures
            Self::spec_forward(m) matches Some(r) ==> (Self::spec_back(r) matches Some(m2)
                ==> M1::preferred_right(m2)),
    ;
}

/// Stability at the left for a mapping composed with `M1`.
///
/// Stability is an additional requirement for the composite's [`LandsLeft`]
/// property. In the composition of `M1` and `Self`, stability at the left
/// means that for any well-formed middle value `m` preferred by `Self`, the
/// `M1` mapping will round trip `m` to a value `Self` still prefers.
pub trait StableAtLeft<M1: SpecMapping>: SpecMapping<Left = M1::Right> {
    proof fn stable_at_left(m: Self::Left)
        requires
            canon_left::<Self>(m),
        ensures
            M1::spec_back(m) matches Some(l) ==> (M1::spec_forward(l) matches Some(m2)
                ==> Self::preferred_left(m2)),
    ;
}

/// [`StableAtLeft`] for a pair of mappings gives [`StableAtRight`] for the
/// reversed pair.
impl<M1: SpecMapping, M2: StableAtLeft<M1>> StableAtRight<Rev<M2>> for Rev<M1> {
    proof fn stable_at_right(m: M1::Right) {
        M2::stable_at_left(m);
    }
}

/// [`StableAtRight`] for a pair of mappings gives [`StableAtLeft`] for the
/// reversed pair.
impl<M1: SpecMapping, M2: StableAtRight<M1>> StableAtLeft<Rev<M2>> for Rev<M1> {
    proof fn stable_at_left(m: M1::Right) {
        M2::stable_at_right(m);
    }
}

/// The [`LandsRight`] property for the sequential composition [`Then<M1, M2>`].
///
/// Holds when the component mappings satisfy [`LandsRight`], and the second
/// satisfies [`StableAtRight`].
impl<
    M1: LandsRight,
    M2: SpecMapping<Left = M1::Right> + LandsRight + StableAtRight<M1>,
> LandsRight for Then<M1, M2> {
    proof fn lands_right(l: M1::Left) {
        if let Some(m) = M1::spec_forward(l) {
            M1::lands_right(l);
            M2::lands_right(m);
            M2::stable_at_right(m);
        }
    }
}

/// The [`LandsLeft`] property for the sequential composition [`Then<M1, M2>`].
///
/// Holds when the component mappings satisfy [`LandsLeft`], and the second
/// satisfies [`StableAtLeft`].
impl<
    M1: LandsLeft,
    M2: SpecMapping<Left = M1::Right> + LandsLeft + StableAtLeft<M1>,
> LandsLeft for Then<M1, M2> {
    proof fn lands_left(r: M2::Right) {
        // Prove the mirrored lands-left property using the lands-right property
        // of the reversed composition.
        <Then<Rev<M2>, Rev<M1>> as LandsRight>::lands_right(r);
    }
}

/// The [`TotalForward`] property for the sequential composition [`Then<M1, M2>`].
///
/// Holds when the component mappings satisfy [`TotalForward`], and the first
/// satisfies [`LandsRight`], which keeps middle values well-formed.
impl<
    M1: TotalForward + LandsRight,
    M2: SpecMapping<Left = M1::Right> + TotalForward,
> TotalForward for Then<M1, M2> {
    proof fn total_forward(l: M1::Left) {
        M1::total_forward(l);
        if let Some(m) = M1::spec_forward(l) {
            M1::lands_right(l);
            M2::total_forward(m);
        }
    }
}

/// The [`TotalBackward`] property for the sequential composition [`Then<M1, M2>`].
///
/// Holds when the component mappings satisfy [`TotalBackward`], and the second
/// satisfies [`LandsLeft`], which keeps middle values well-formed.
impl<
    M1: TotalBackward,
    M2: SpecMapping<Left = M1::Right> + TotalBackward + LandsLeft,
> TotalBackward for Then<M1, M2> {
    proof fn total_backward(r: M2::Right) {
        // Prove the mirrored total-backward property using the total-forward
        // property of the reversed composition.
        <Then<Rev<M2>, Rev<M1>> as TotalForward>::total_forward(r);
    }
}

#[cfg(verus_keep_ghost)]
mod spec_tests {
    use super::*;
    use crate::{WellFormed, assert_bijection, assert_total_backward, assert_total_forward};

    /// The stability properties hold for mappings that prefer different middle
    /// values.
    ///
    /// The fixture is two mappings, and each of their properties holds with an
    /// empty proof:
    ///
    /// * `Pad: Value { v } <-> Padded { v, pad: 0 }`
    /// * `Swap: Padded { v, pad } <-> Swapped { first: pad, second: v }`
    ///
    /// So `Pad` prefers padding 0, while `Swap` prefers every padding value.
    proof fn test_then_preferences_differ() {
        assert_bijection::<Then<Pad, Swap>, _, _>();
        assert_total_forward::<Then<Pad, Swap>>();
        assert_total_backward::<Then<Pad, Swap>>();
    }

    /// Composing the reversed mappings in the reverse order keeps every property.
    proof fn test_then_reversed_mappings() {
        assert_bijection::<Then<Rev<Swap>, Rev<Pad>>, _, _>();
        assert_total_forward::<Then<Rev<Swap>, Rev<Pad>>>();
        assert_total_backward::<Then<Rev<Swap>, Rev<Pad>>>();
    }

    /// A value.
    struct Value {
        v: u8,
    }

    impl WellFormed for Value {

    }

    /// A value with a padding field.
    struct Padded {
        v: u8,
        pad: u8,
    }

    impl WellFormed for Padded {

    }

    /// The two fields of a padded value, padding first.
    struct Swapped {
        first: u8,
        second: u8,
    }

    impl WellFormed for Swapped {

    }

    /// Pads a value with 0 and drops the padding coming back, so it prefers padding 0.
    struct Pad;

    impl SpecMapping for Pad {
        type Left = Value;

        type Right = Padded;

        closed spec fn spec_forward(l: Value) -> Option<Padded> {
            Some(Padded { v: l.v, pad: 0 })
        }

        closed spec fn spec_back(r: Padded) -> Option<Value> {
            Some(Value { v: r.v })
        }

        closed spec fn preferred_right(r: Padded) -> bool {
            r.pad == 0
        }
    }

    impl Mapping for Pad {
        fn forward(l: Value) -> Option<Padded> {
            Some(Padded { v: l.v, pad: 0 })
        }

        fn back(r: Padded) -> Option<Value> {
            Some(Value { v: r.v })
        }
    }

    impl RoundTripLeft for Pad {
        proof fn round_trip_left(l: Value) {
        }
    }

    impl RoundTripRight for Pad {
        proof fn round_trip_right(r: Padded) {
        }
    }

    impl LandsRight for Pad {
        proof fn lands_right(l: Value) {
        }
    }

    impl LandsLeft for Pad {
        proof fn lands_left(r: Padded) {
        }
    }

    impl TotalForward for Pad {
        proof fn total_forward(l: Value) {
        }
    }

    impl TotalBackward for Pad {
        proof fn total_backward(r: Padded) {
        }
    }

    /// Swaps the two fields, keeping both, so it prefers every value.
    struct Swap;

    impl SpecMapping for Swap {
        type Left = Padded;

        type Right = Swapped;

        closed spec fn spec_forward(l: Padded) -> Option<Swapped> {
            Some(Swapped { first: l.pad, second: l.v })
        }

        closed spec fn spec_back(r: Swapped) -> Option<Padded> {
            Some(Padded { v: r.second, pad: r.first })
        }
    }

    impl Mapping for Swap {
        fn forward(l: Padded) -> Option<Swapped> {
            Some(Swapped { first: l.pad, second: l.v })
        }

        fn back(r: Swapped) -> Option<Padded> {
            Some(Padded { v: r.second, pad: r.first })
        }
    }

    impl RoundTripLeft for Swap {
        proof fn round_trip_left(l: Padded) {
        }
    }

    impl RoundTripRight for Swap {
        proof fn round_trip_right(r: Swapped) {
        }
    }

    impl LandsRight for Swap {
        proof fn lands_right(l: Padded) {
        }
    }

    impl LandsLeft for Swap {
        proof fn lands_left(r: Swapped) {
        }
    }

    impl TotalForward for Swap {
        proof fn total_forward(l: Padded) {
        }
    }

    impl TotalBackward for Swap {
        proof fn total_backward(r: Swapped) {
        }
    }

    // `Swap` satisfies the stability properties. Since it prefers every middle
    // value, they hold trivially.
    impl StableAtRight<Pad> for Swap {
        proof fn stable_at_right(m: Padded) {
        }
    }

    impl StableAtLeft<Pad> for Swap {
        proof fn stable_at_left(m: Padded) {
        }
    }

}

} // verus!
