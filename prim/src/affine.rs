//! Refined types for unsigned integers in arithmetic progression.
use bidir::{
    LandsLeft, LandsRight, Mapping, RoundTripLeft, RoundTripRight, SpecMapping, TotalForward,
    WellFormed,
};
#[cfg(verus_keep_ghost)]
use vstd::arithmetic::{
    div_mod::{lemma_div_multiples_vanish, lemma_fundamental_div_mod, lemma_mod_multiples_basic},
    mul::{lemma_mul_inequality, lemma_mul_is_commutative, lemma_mul_upper_bound},
};
use vstd::prelude::*;

use paste::paste;

use crate::refined::BaseType;
use crate::umax::{U8Max, U16Max};

/// Define an unsigned integer refined to an arithmetic progression.
macro_rules! define_affine_type {
    ($Ty:ident, $V:ident, $ITy:ident, $I:ident) => {
        verus! {

        #[doc = concat!(
            "An unsigned integer on an arithmetic progression, with `",
            stringify!($V), "` elements indexed by a `", stringify!($I), "`."
        )]
        ///
        /// The value is the element of the arithmetic progression, stored
        /// as its index in the progression.  The element at index `i` is
        /// `MIN + STRIDE * i`, up to `LAST_INDEX`.  A value off the
        /// arithmetic progression is unrepresentable.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $Ty<const MIN: $V, const STRIDE: $V, const LAST_INDEX: $I> {
            i: $ITy<LAST_INDEX>,
        }

        impl<
            const MIN: $V,
            const STRIDE: $V,
            const LAST_INDEX: $I,
        > View for $Ty<MIN, STRIDE, LAST_INDEX> {
            type V = $V;

            open spec fn view(&self) -> $V {
                (MIN as nat + self.spec_index()@ as nat * STRIDE as nat) as $V
            }
        }

        impl<
            const MIN: $V,
            const STRIDE: $V,
            const LAST_INDEX: $I,
        > WellFormed for $Ty<MIN, STRIDE, LAST_INDEX> {
            open spec fn wf(self) -> bool {
                Self::spec_params_wf() && self.spec_index().wf()
            }
        }

        impl<const MIN: $V, const STRIDE: $V, const LAST_INDEX: $I> $Ty<MIN, STRIDE, LAST_INDEX> {
            /// Type invariant coincides with the well-formed property.
            #[verifier::type_invariant]
            closed spec fn inv(self) -> bool {
                self.wf()
            }

            /// The largest element in the arithmetic progression.
            pub open spec fn largest() -> nat {
                MIN as nat + LAST_INDEX as nat * STRIDE as nat
            }

            /// Reports whether the parameters are well-formed.
            ///
            /// Requires that the stride is positive, and the largest element
            /// of the progression fits its backing type.
            pub open spec fn spec_params_wf() -> bool {
                STRIDE > 0 && Self::largest() <= $V::MAX
            }

            /// Reports whether the parameters are well-formed.
            pub const fn params_wf() -> bool
                returns
                    Self::spec_params_wf(),
            {
                proof {
                    lemma_mul_upper_bound(
                        LAST_INDEX as int,
                        $I::MAX as int,
                        STRIDE as int,
                        $V::MAX as int,
                    );
                }
                STRIDE > 0 && (MIN as u32) + (LAST_INDEX as u32) * (STRIDE as u32) <= $V::MAX as u32
            }

            /// The index of this element.
            pub closed spec fn spec_index(self) -> $ITy<LAST_INDEX> {
                self.i
            }

            /// The element at the given index.
            pub closed spec fn spec_element(i: $ITy<LAST_INDEX>) -> Self {
                $Ty { i }
            }

            /// Rebuilding an element from its index recovers the element.
            pub broadcast proof fn lemma_element_of_index(self)
                ensures
                    Self::spec_element(#[trigger] self.spec_index()) == self,
            {
            }

            /// Indexing the element at an index recovers that index.
            pub broadcast proof fn lemma_index_of_element(i: $ITy<LAST_INDEX>)
                ensures
                    #[trigger] Self::spec_element(i).spec_index() == i,
            {
            }

            pub broadcast group group_lemmas {
                $Ty::lemma_element_of_index,
                $Ty::lemma_index_of_element,
            }
        }

        impl<
            const MIN: $V,
            const STRIDE: $V,
            const LAST_INDEX: $I,
        > BaseType for $Ty<MIN, STRIDE, LAST_INDEX> {
            open spec fn spec_new(v: $V) -> Option<Self> {
                if Self::spec_params_wf() && MIN <= v && (v - MIN) % (STRIDE as int) == 0 && (v - MIN)
                    / (STRIDE as int) <= LAST_INDEX {
                    Some(Self::spec_element($ITy::spec_from_bits(((v - MIN) / (STRIDE as int)) as $I)))
                } else {
                    None
                }
            }

            fn new(v: $V) -> Option<Self> {
                broadcast use $ITy::group_lemmas;

                proof {
                    Self::lemma_view_of_new(v);
                }
                if !Self::params_wf() || v < MIN {
                    return None;
                }
                let stride = u32::from(STRIDE);
                let d = u32::from(v) - u32::from(MIN);
                if d % stride != 0 {
                    return None;
                }
                let Ok(i) = $I::try_from(d / stride) else {
                    return None;
                };
                match $ITy::<LAST_INDEX>::new(i) {
                    Some(i) => Some($Ty { i }),
                    None => None,
                }
            }

            fn value(self) -> $V {
                proof {
                    use_type_invariant(self);
                    lemma_mul_inequality(self.spec_index()@ as int, LAST_INDEX as int, STRIDE as int);
                    self.lemma_new_of_view();
                }
                let v = u32::from(MIN) + u32::from(self.i.value()) * u32::from(STRIDE);
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "the largest element fits its backing type, which the parameters ensure"
                )]
                let r = v as $V;
                r
            }

            proof fn lemma_view_of_new(v: $V) {
                let s = STRIDE as int;
                let u = v - MIN;
                let i = u / s;
                if Self::spec_new(v) is Some {
                    $ITy::<LAST_INDEX>::lemma_view_of_from_bits(i as $I);
                    lemma_fundamental_div_mod(u, s);
                    lemma_mul_is_commutative(s, i);
                }
            }

            proof fn lemma_new_of_view(self) {
                let s = STRIDE as int;
                let i = self.spec_index()@ as int;

                // Bound the offset `i * s` by the largest element's.
                lemma_mul_inequality(i, LAST_INDEX as int, s);

                // Divide the offset by the stride, exactly, back to `i`.
                lemma_mod_multiples_basic(i, s);
                lemma_mul_is_commutative(s, i);
                lemma_div_multiples_vanish(i, s);

                // Rebuild the index from `i`.
                self.spec_index().lemma_from_bits_of_view();
            }
        }

        } // verus!
        paste! {
            #[doc = concat!("A `", stringify!($V), "` element of the form `SCALE * i`.")]
            pub type [< Scaled $V:upper In $I:upper >]<const SCALE: $V, const LAST_INDEX: $I> =
                $Ty<0, SCALE, LAST_INDEX>;

            #[doc = concat!("A `", stringify!($V), "` element of the form `OFFSET + i`.")]
            pub type [< Offset $V:upper In $I:upper >]<const OFFSET: $V, const LAST_INDEX: $I> =
                $Ty<OFFSET, 1, LAST_INDEX>;
        }
    };
}

/// Define the mapping between an element of a progression and the index
/// representing it.
macro_rules! define_affine_repr {
    ($Ty:ident, $RTy:ident, $V:ident, $ITy:ident, $I:ident) => {
        verus! {

        #[doc = concat!(
            "The mapping between a `", stringify!($V), "` element and the `",
            stringify!($I), "` index representing it."
        )]
        #[derive(Debug)]
        pub struct $Ty<const MIN: $V, const STRIDE: $V, const LAST_INDEX: $I>;

        impl<
            const MIN: $V,
            const STRIDE: $V,
            const LAST_INDEX: $I,
        > SpecMapping for $Ty<MIN, STRIDE, LAST_INDEX> {
            type Left = $RTy<MIN, STRIDE, LAST_INDEX>;

            type Right = $ITy<LAST_INDEX>;

            open spec fn spec_forward(l: $RTy<MIN, STRIDE, LAST_INDEX>) -> Option<$ITy<LAST_INDEX>> {
                Some(l.spec_index())
            }

            open spec fn spec_back(r: $ITy<LAST_INDEX>) -> Option<$RTy<MIN, STRIDE, LAST_INDEX>> {
                if $RTy::<MIN, STRIDE, LAST_INDEX>::spec_params_wf() {
                    Some($RTy::<MIN, STRIDE, LAST_INDEX>::spec_element(r))
                } else {
                    None
                }
            }
        }

        impl<
            const MIN: $V,
            const STRIDE: $V,
            const LAST_INDEX: $I,
        > Mapping for $Ty<MIN, STRIDE, LAST_INDEX> {
            fn forward(l: $RTy<MIN, STRIDE, LAST_INDEX>) -> Option<$ITy<LAST_INDEX>> {
                Some(l.i)
            }

            fn back(r: $ITy<LAST_INDEX>) -> Option<$RTy<MIN, STRIDE, LAST_INDEX>> {
                if !$RTy::<MIN, STRIDE, LAST_INDEX>::params_wf() {
                    return None;
                }
                proof {
                    use_type_invariant(r);
                }
                Some($RTy { i: r })
            }
        }

        impl<
            const MIN: $V,
            const STRIDE: $V,
            const LAST_INDEX: $I,
        > RoundTripLeft for $Ty<MIN, STRIDE, LAST_INDEX> {
            proof fn round_trip_left(l: $RTy<MIN, STRIDE, LAST_INDEX>) {
            }
        }

        impl<
            const MIN: $V,
            const STRIDE: $V,
            const LAST_INDEX: $I,
        > RoundTripRight for $Ty<MIN, STRIDE, LAST_INDEX> {
            proof fn round_trip_right(r: $ITy<LAST_INDEX>) {
            }
        }

        impl<
            const MIN: $V,
            const STRIDE: $V,
            const LAST_INDEX: $I,
        > LandsRight for $Ty<MIN, STRIDE, LAST_INDEX> {
            proof fn lands_right(l: $RTy<MIN, STRIDE, LAST_INDEX>) {
            }
        }

        impl<
            const MIN: $V,
            const STRIDE: $V,
            const LAST_INDEX: $I,
        > LandsLeft for $Ty<MIN, STRIDE, LAST_INDEX> {
            proof fn lands_left(r: $ITy<LAST_INDEX>) {
            }
        }

        impl<
            const MIN: $V,
            const STRIDE: $V,
            const LAST_INDEX: $I,
        > TotalForward for $Ty<MIN, STRIDE, LAST_INDEX> {
            proof fn total_forward(l: $RTy<MIN, STRIDE, LAST_INDEX>) {
            }
        }

        } // verus!
        paste! {
            #[doc = concat!(
                "The mapping between a scaled `", stringify!($V), "` element and its `",
                stringify!($I), "` index."
            )]
            pub type [< Scaled $V:upper In $I:upper Repr >]<const SCALE: $V, const LAST_INDEX: $I> =
                $Ty<0, SCALE, LAST_INDEX>;

            #[doc = concat!(
                "The mapping between an offset `", stringify!($V), "` element and its `",
                stringify!($I), "` index."
            )]
            pub type [< Offset $V:upper In $I:upper Repr >]<const OFFSET: $V, const LAST_INDEX: $I> =
                $Ty<OFFSET, 1, LAST_INDEX>;
        }
    };
}

/// Define the progression types for `$V` elements held in an `$I` index.
macro_rules! define_affine {
    ($V:ident in $I:ident) => {
        paste! {
            define_affine_type!([< Affine $V:upper In $I:upper >], $V, [< $I:upper Max >], $I);

            define_affine_repr!(
                [< Affine $V:upper In $I:upper Repr >],
                [< Affine $V:upper In $I:upper >],
                $V,
                [< $I:upper Max >],
                $I
            );
        }
    };
}

define_affine!(u8 in u8);
define_affine!(u16 in u8);
define_affine!(u16 in u16);

verus! {

pub broadcast group group_affine_lemmas {
    AffineU8InU8::group_lemmas,
    AffineU16InU8::group_lemmas,
    AffineU16InU16::group_lemmas,
}

#[cfg(verus_keep_ghost)]
mod spec_tests {
    use super::*;
    use bidir::assert_bijection;

    /// A load offset in steps of eight, indexed by a twelve-bit field.
    proof fn test_scaled_offset() {
        assert_bijection::<ScaledU16InU16Repr<8, 4095>, _, _>();
        assert(ScaledU16InU16::<8, 4095>::spec_params_wf());
        assert(ScaledU16InU16::<8, 4095>::largest() == 32760);
    }

    /// An offset in steps of sixteen, indexed by a six-bit field.
    proof fn test_wider_element_offset() {
        assert_bijection::<ScaledU16InU8Repr<16, 63>, _, _>();
        assert(ScaledU16InU8::<16, 63>::spec_params_wf());
        assert(ScaledU16InU8::<16, 63>::largest() == 1008);
    }

    /// An immediate from 1 to 64, indexed by a six-bit field.
    proof fn test_offset_immediate() {
        assert_bijection::<OffsetU8InU8Repr<1, 63>, _, _>();
        assert(OffsetU8InU8::<1, 63>::spec_params_wf());
        assert(OffsetU8InU8::<1, 63>::largest() == 64);
    }

    /// The general case, which neither alias names.
    proof fn test_minimum_and_stride() {
        assert_bijection::<AffineU16InU8Repr<100, 4, 63>, _, _>();
        assert(AffineU16InU8::<100, 4, 63>::spec_params_wf());
        assert(AffineU16InU8::<100, 4, 63>::largest() == 352);
    }

    /// An element holds the value it was built from.
    proof fn test_element_of_new(v: u16)
        requires
            v % 8 == 0,
            v <= 32760,
    {
        ScaledU16InU16::<8, 4095>::lemma_view_of_new(v);
        assert(ScaledU16InU16::<8, 4095>::spec_new(v) matches Some(m) && m@ == v);
    }

    /// Forward yields the index the element is stored as.
    proof fn test_index_of_element(m: ScaledU16InU16<8, 4095>)
        requires
            m.wf(),
    {
        assert(ScaledU16InU16Repr::<8, 4095>::spec_forward(m) matches Some(i) && i@ * 8 == m@);
    }

}

} // verus!
