//! Refined types: a base type narrowed by a predicate.
use core::marker::PhantomData;

use bidir::WellFormed;
use vstd::prelude::*;

verus! {

/// The base of a refined type.
pub trait BaseType: Sized + Copy + View + WellFormed {
    /// The value equal to `v`, where the type holds one.
    spec fn spec_new(v: Self::V) -> Option<Self>;

    /// Construct from a raw value, rejecting one the type does not hold.
    fn new(v: Self::V) -> (r: Option<Self>)
        ensures
            r matches Some(m) ==> m.wf() && m@ == v,
        returns
            Self::spec_new(v),
    ;

    /// The contained value.
    fn value(self) -> (r: Self::V)
        ensures
            r == self@,
            Self::spec_new(r) == Some(self),
    ;

    /// A value built from a raw value is well formed and its view is the raw value.
    proof fn lemma_view_of_new(v: Self::V)
        ensures
            Self::spec_new(v) matches Some(m) ==> m.wf() && m@ == v,
    ;

    /// Rebuilding a well-formed value from its view recovers the value.
    proof fn lemma_new_of_view(self)
        requires
            self.wf(),
        ensures
            Self::spec_new(self@) == Some(self),
    ;
}

/// A predicate on values of type `T`.
pub trait Predicate<T> {
    /// Reports whether the predicate holds of `v`.
    spec fn spec_holds(v: T) -> bool;

    /// Reports whether the predicate holds of `v`.
    fn holds(v: &T) -> bool
        returns
            Self::spec_holds(*v),
    ;
}

/// The predicate that `P` does not hold.
#[derive(Debug, PartialEq, Eq)]
pub struct Not<P>(PhantomData<P>);

impl<T, P: Predicate<T>> Predicate<T> for Not<P> {
    open spec fn spec_holds(v: T) -> bool {
        !P::spec_holds(v)
    }

    fn holds(v: &T) -> bool {
        !P::holds(v)
    }
}

/// The predicate that both `P` and `Q` hold.
#[derive(Debug, PartialEq, Eq)]
pub struct And<P, Q>(PhantomData<(P, Q)>);

impl<T, P: Predicate<T>, Q: Predicate<T>> Predicate<T> for And<P, Q> {
    open spec fn spec_holds(v: T) -> bool {
        P::spec_holds(v) && Q::spec_holds(v)
    }

    fn holds(v: &T) -> bool {
        P::holds(v) && Q::holds(v)
    }
}

/// The predicate that `P` or `Q` holds.
#[derive(Debug, PartialEq, Eq)]
pub struct Or<P, Q>(PhantomData<(P, Q)>);

impl<T, P: Predicate<T>, Q: Predicate<T>> Predicate<T> for Or<P, Q> {
    open spec fn spec_holds(v: T) -> bool {
        P::spec_holds(v) || Q::spec_holds(v)
    }

    fn holds(v: &T) -> bool {
        P::holds(v) || Q::holds(v)
    }
}

/// The predicate that a value lies in `LO..=HI`.
#[derive(Debug, PartialEq, Eq)]
pub struct InRange<const LO: i64, const HI: i64>;

} // verus!
/// Define the range predicate on an unsigned integer.
macro_rules! define_in_range {
    ($B:ident) => {
        verus! {

        impl<const LO: i64, const HI: i64> Predicate<$B> for InRange<LO, HI> {
            open spec fn spec_holds(v: $B) -> bool {
                LO <= v as i64 && v as i64 <= HI
            }

            fn holds(v: &$B) -> bool {
                LO <= i64::from(*v) && i64::from(*v) <= HI
            }
        }

        } // verus!
    };
}

define_in_range!(u8);
define_in_range!(u16);
define_in_range!(u32);

verus! {

/// A value of the base type `B` that the predicate `P` holds of.
///
/// A value the predicate does not hold of is unrepresentable.
#[derive(Debug, PartialEq, Eq)]
pub struct Refined<B: BaseType, P: Predicate<B::V>> {
    base: B,
    predicate: PhantomData<P>,
}

impl<B: BaseType, P: Predicate<B::V>> Clone for Refined<B, P> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<B: BaseType, P: Predicate<B::V>> Copy for Refined<B, P> {

}

impl<B: BaseType, P: Predicate<B::V>> View for Refined<B, P> {
    type V = B::V;

    open spec fn view(&self) -> B::V {
        self.spec_base()@
    }
}

impl<B: BaseType, P: Predicate<B::V>> WellFormed for Refined<B, P> {
    open spec fn wf(self) -> bool {
        self.spec_base().wf() && P::spec_holds(self@)
    }
}

impl<B: BaseType, P: Predicate<B::V>> Refined<B, P> {
    /// Type invariant coincides with the well-formed property.
    #[verifier::type_invariant]
    closed spec fn inv(self) -> bool {
        self.wf()
    }

    /// The value of the base type.
    pub closed spec fn spec_base(self) -> B {
        self.base
    }

    /// The value holding the given value of the base type.
    pub closed spec fn spec_from_base(base: B) -> Self {
        Refined { base, predicate: PhantomData }
    }
}

impl<B: BaseType, P: Predicate<B::V>> BaseType for Refined<B, P> {
    open spec fn spec_new(v: B::V) -> Option<Self> {
        match B::spec_new(v) {
            Some(base) => if P::spec_holds(v) {
                Some(Self::spec_from_base(base))
            } else {
                None
            },
            None => None,
        }
    }

    fn new(v: B::V) -> Option<Self> {
        if !P::holds(&v) {
            return None;
        }
        let base = B::new(v)?;
        Some(Refined { base, predicate: PhantomData })
    }

    fn value(self) -> B::V {
        proof {
            use_type_invariant(self);
        }
        self.base.value()
    }

    proof fn lemma_view_of_new(v: B::V) {
        B::lemma_view_of_new(v);
    }

    proof fn lemma_new_of_view(self) {
        self.base.lemma_new_of_view();
    }
}

#[cfg(verus_keep_ghost)]
mod spec_tests {
    use super::*;
    use crate::affine::OffsetU8InU8;
    use crate::bits::{b3, b8};

    /// A three-bit field that is never `0b011`.
    type ExceptThree = Refined<b3, Not<InRange<0b011, 0b011>>>;

    /// The type holds every three-bit value but the one excluded.
    proof fn test_excluded_value() {
        assert(ExceptThree::spec_new(0b000) is Some);
        assert(ExceptThree::spec_new(0b010) is Some);
        assert(ExceptThree::spec_new(0b101) is Some);
        assert(ExceptThree::spec_new(0b110) is Some);
        assert(ExceptThree::spec_new(0b111) is Some);
        assert(ExceptThree::spec_new(0b011) is None);
        assert(ExceptThree::spec_new(8) is None);
    }

    /// A value built from a literal the type holds is well formed and views
    /// as the literal.
    proof fn test_literal_lands() {
        ExceptThree::lemma_view_of_new(0b010);
        assert(ExceptThree::spec_new(0b010) matches Some(m) && m.wf() && m@ == 0b010);
    }

    /// A well-formed value is rebuilt from its view, and its view is a
    /// three-bit value other than `0b011`.
    proof fn test_round_trip(x: ExceptThree)
        requires
            x.wf(),
    {
        x.lemma_new_of_view();
        assert(ExceptThree::spec_new(x@) == Some(x));
        assert(x@ <= 7 && x@ != 0b011);
    }

    /// An offset progression holds its elements and nothing else.
    proof fn test_offset_base() {
        assert(OffsetU8InU8::<4, 3>::spec_new(4) is Some);
        assert(OffsetU8InU8::<4, 3>::spec_new(5) is Some);
        assert(OffsetU8InU8::<4, 3>::spec_new(6) is Some);
        assert(OffsetU8InU8::<4, 3>::spec_new(7) is Some);
        assert(OffsetU8InU8::<4, 3>::spec_new(3) is None);
        assert(OffsetU8InU8::<4, 3>::spec_new(8) is None);
    }

    /// A three-bit field that is never `0`, `3` or `5`, over the progression
    /// from `1` to `7`.
    type ExceptThreeFive = Refined<OffsetU8InU8<1, 6>, Not<Or<InRange<3, 3>, InRange<5, 5>>>>;

    /// A predicate narrows a progression base, leaving two gaps.
    proof fn test_progression_base(x: ExceptThreeFive)
        requires
            x.wf(),
    {
        assert(ExceptThreeFive::spec_new(1) is Some);
        assert(ExceptThreeFive::spec_new(2) is Some);
        assert(ExceptThreeFive::spec_new(4) is Some);
        assert(ExceptThreeFive::spec_new(7) is Some);
        assert(ExceptThreeFive::spec_new(0) is None);
        assert(ExceptThreeFive::spec_new(3) is None);
        assert(ExceptThreeFive::spec_new(5) is None);
        assert(ExceptThreeFive::spec_new(8) is None);

        ExceptThreeFive::lemma_view_of_new(4);
        assert(ExceptThreeFive::spec_new(4) matches Some(m) && m.wf() && m@ == 4);

        x.lemma_new_of_view();
        assert(ExceptThreeFive::spec_new(x@) == Some(x));
    }

    /// A byte from `16` to `31` except `20` to `23`.
    type RangeWithGap = Refined<b8, And<InRange<16, 31>, Not<InRange<20, 23>>>>;

    /// A conjunction holds where both predicates do.
    proof fn test_conjunction() {
        assert(RangeWithGap::spec_new(16) is Some);
        assert(RangeWithGap::spec_new(24) is Some);
        assert(RangeWithGap::spec_new(15) is None);
        assert(RangeWithGap::spec_new(20) is None);
        assert(RangeWithGap::spec_new(32) is None);
    }

}

} // verus!
