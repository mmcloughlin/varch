//! Refined types for signed integers stored as two's complement.
#![expect(
    trivial_numeric_casts,
    reason = "casts within macro-generated types can be no-ops"
)]

use bidir::{
    LandsLeft, LandsRight, Mapping, RoundTripLeft, RoundTripRight, SpecMapping, TotalForward,
    WellFormed,
};
#[cfg(verus_keep_ghost)]
use vstd::arithmetic::{
    div_mod::lemma_fundamental_div_mod,
    mul::{
        lemma_mul_inequality, lemma_mul_is_commutative, lemma_mul_is_distributive_sub_other_way,
        lemma_mul_unary_negation, lemma_mul_upper_bound,
    },
};
use vstd::prelude::*;

use paste::paste;

use crate::refined::BaseType;
use crate::umax::{U8Max, U16Max, U32Max};

/// Define a signed integer that is a multiple of a scale, stored as two's
/// complement.
macro_rules! define_signed_type {
    ($Ty:ident, $V:ident, $S:ident, $ITy:ident, $I:ident) => {
        verus! {

        #[doc = concat!(
            "A signed `", stringify!($V), "` multiple of `SCALE`, stored in a `", stringify!($I),
            "` as `N`-bit two's complement, where `LAST_INDEX` is `2^N - 1`."
        )]
        ///
        /// The stored bits represent the value divided by the scale, so the type
        /// holds the multiples of `SCALE` from `-2^(N-1) * SCALE` to
        /// `(2^(N-1) - 1) * SCALE`.  Any other value is unrepresentable.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $Ty<const SCALE: $S, const LAST_INDEX: $I> {
            b: $ITy<LAST_INDEX>,
        }

        impl<const SCALE: $S, const LAST_INDEX: $I> View for $Ty<SCALE, LAST_INDEX> {
            type V = $V;

            open spec fn view(&self) -> $V {
                (Self::signed(self.spec_bits()@ as nat) * SCALE as int) as $V
            }
        }

        impl<const SCALE: $S, const LAST_INDEX: $I> WellFormed for $Ty<SCALE, LAST_INDEX> {
            open spec fn wf(self) -> bool {
                Self::spec_params_wf() && self.spec_bits().wf()
            }
        }

        impl<const SCALE: $S, const LAST_INDEX: $I> $Ty<SCALE, LAST_INDEX> {
            /// Type invariant coincides with the well-formed property.
            #[verifier::type_invariant]
            closed spec fn inv(self) -> bool {
                self.wf()
            }

            /// The modulus of the two's complement: the number of values the
            /// bits take.
            pub open spec fn modulus() -> nat {
                LAST_INDEX as nat + 1
            }

            /// Bits read as two's complement.
            pub open spec fn signed(b: nat) -> int {
                if b < Self::modulus() / 2 {
                    b as int
                } else {
                    b - Self::modulus()
                }
            }

            /// The bits holding the element at index `i`, its position counting
            /// from the smallest.
            pub open spec fn bits_of_index(i: nat) -> nat {
                if i < Self::modulus() / 2 {
                    i + Self::modulus() / 2
                } else {
                    (i - Self::modulus() / 2) as nat
                }
            }

            /// The smallest element.
            pub open spec fn smallest() -> int {
                -(Self::modulus() / 2 * SCALE as int)
            }

            /// The largest element.
            pub open spec fn largest() -> int {
                (Self::modulus() / 2 - 1) * SCALE as int
            }

            /// Reports whether the modulus is `2^N` for some positive `N`.
            pub open spec fn modulus_wf() -> bool {
                // The modulus is at most the stored type's count of values,
                // itself a power of two, so it is a power of two exactly when
                // it divides that count. Evenness rules out `2^0`.
                &&& Self::modulus() % 2 == 0
                &&& ($I::MAX as nat + 1) % Self::modulus() == 0
            }

            /// Reports whether the parameters are well-formed.
            ///
            /// Requires that the scale is positive, that `LAST_INDEX` is
            /// `2^N - 1` for some positive `N`, and that both ends fit the
            /// backing type.
            pub open spec fn spec_params_wf() -> bool {
                &&& SCALE > 0
                &&& Self::modulus_wf()
                &&& $V::MIN <= Self::smallest()
                &&& Self::largest() <= $V::MAX
            }

            /// Reports whether the parameters are well-formed.
            pub const fn params_wf() -> bool
                returns
                    Self::spec_params_wf(),
            {
                let modulus = LAST_INDEX as i64 + 1;
                let modulus_wf = modulus % 2 == 0 && ($I::MAX as i64 + 1) % modulus == 0;
                if SCALE == 0 || !modulus_wf {
                    return false;
                }
                let half = modulus / 2;
                let scale = SCALE as i64;
                proof {
                    lemma_mul_upper_bound(
                        half as int,
                        ($I::MAX as int + 1) / 2,
                        scale as int,
                        $S::MAX as int,
                    );
                    lemma_mul_inequality(half - 1, half as int, scale as int);
                }
                $V::MIN as i64 <= -(half * scale) && (half - 1) * scale <= $V::MAX as i64
            }

            /// The bits holding this element.
            pub closed spec fn spec_bits(self) -> $ITy<LAST_INDEX> {
                self.b
            }

            /// The element the bits hold.
            pub closed spec fn spec_element(b: $ITy<LAST_INDEX>) -> Self {
                $Ty { b }
            }

            /// The element equal to `v`, where there is one.
            pub open spec fn spec_new(v: $V) -> Option<Self> {
                let u = v - Self::smallest();
                if Self::spec_params_wf() && 0 <= u && u % (SCALE as int) == 0 && u / (SCALE as int)
                    <= LAST_INDEX {
                    Some(
                        Self::spec_element(
                            $ITy::spec_from_bits(
                                Self::bits_of_index((u / (SCALE as int)) as nat) as $I,
                            ),
                        ),
                    )
                } else {
                    None
                }
            }

            /// The element equal to the integer `v`, where there is one.
            pub open spec fn spec_from_int(v: int) -> Option<Self> {
                if $V::MIN <= v <= $V::MAX {
                    Self::spec_new(v as $V)
                } else {
                    None
                }
            }

            /// Constructs a value equal to `v`, if it is representable.
            pub fn new(v: $V) -> (r: Option<Self>)
                ensures
                    r matches Some(m) ==> m@ == v,
                returns
                    Self::spec_new(v),
            {
                proof {
                    Self::lemma_view_of_new(v);
                }
                if !Self::params_wf() {
                    return None;
                }

                // The element's distance from the smallest, which is
                // `-(half * scale)`.
                //
                // The sum is in `i128`, since for an `i64` value it can need 65
                // bits.
                let scale = u64::from(SCALE);
                let modulus = u64::from(LAST_INDEX) + 1;
                let half = modulus / 2;
                let Ok(u) = u64::try_from(i128::from(v) + i128::from(half * scale)) else {
                    return None;
                };

                // Its index.
                if u % scale != 0 {
                    return None;
                }
                let i = u / scale;
                if i >= modulus {
                    return None;
                }

                // The bits holding that index.
                let Ok(b) = $I::try_from(if i < half { i + half } else { i - half }) else {
                    return None;
                };
                proof {
                    $ITy::<LAST_INDEX>::lemma_view_of_from_bits(b);
                }
                match $ITy::<LAST_INDEX>::new(b) {
                    Some(b) => Some($Ty { b }),
                    None => None,
                }
            }

            /// An element built from a value is well formed and stands for that value.
            pub broadcast proof fn lemma_view_of_new(v: $V)
                ensures
                    #[trigger] Self::spec_new(v) matches Some(m) ==> m.wf() && m@ == v,
            {
                let h = (Self::modulus() / 2) as int;
                let s = SCALE as int;
                let u = v - Self::smallest();
                let i = u / s;
                if Self::spec_new(v) is Some {
                    $ITy::<LAST_INDEX>::lemma_view_of_from_bits(Self::bits_of_index(i as nat) as $I);
                    lemma_fundamental_div_mod(u, s);
                    lemma_mul_is_commutative(s, i);
                    lemma_mul_is_distributive_sub_other_way(s, i, h);
                }
            }

            /// The represented value.
            pub fn value(self) -> (r: $V)
                ensures
                    r == self@,
            {
                proof {
                    use_type_invariant(self);
                }
                let scale = i64::from(SCALE);
                let modulus = i64::from(LAST_INDEX) + 1;
                let half = modulus / 2;
                let b = i64::from(self.b.value());
                let q = if b < half { b } else { b - modulus };
                proof {
                    lemma_mul_unary_negation(half as int, scale as int);
                    lemma_mul_inequality(-half, q as int, scale as int);
                    lemma_mul_inequality(q as int, half - 1, scale as int);
                }
                let v = q * scale;
                #[allow(
                    clippy::cast_possible_truncation,
                    reason = "Verus proves the cast exact"
                )]
                let r = v as $V;
                r
            }

            /// Rebuilding an element from its bits recovers the element.
            pub broadcast proof fn lemma_element_of_bits(self)
                ensures
                    Self::spec_element(#[trigger] self.spec_bits()) == self,
            {
            }

            /// The element some bits hold has those bits.
            pub broadcast proof fn lemma_bits_of_element(b: $ITy<LAST_INDEX>)
                ensures
                    #[trigger] Self::spec_element(b).spec_bits() == b,
            {
            }

            pub broadcast group group_lemmas {
                $Ty::lemma_view_of_new,
                $Ty::lemma_element_of_bits,
                $Ty::lemma_bits_of_element,
            }
        }

        } // verus!
    };
}

/// Define the mapping between a signed element and its two's complement bits.
macro_rules! define_signed_repr {
    ($Ty:ident, $RTy:ident, $V:ident, $S:ident, $ITy:ident, $I:ident) => {
        verus! {

        #[doc = concat!(
            "The mapping between a signed `", stringify!($V), "` element and the `",
            stringify!($I), "` holding its two's complement."
        )]
        #[derive(Debug)]
        pub struct $Ty<const SCALE: $S, const LAST_INDEX: $I>;

        impl<const SCALE: $S, const LAST_INDEX: $I> SpecMapping for $Ty<SCALE, LAST_INDEX> {
            type Left = $RTy<SCALE, LAST_INDEX>;

            type Right = $ITy<LAST_INDEX>;

            open spec fn spec_forward(l: $RTy<SCALE, LAST_INDEX>) -> Option<$ITy<LAST_INDEX>> {
                Some(l.spec_bits())
            }

            open spec fn spec_back(r: $ITy<LAST_INDEX>) -> Option<$RTy<SCALE, LAST_INDEX>> {
                if $RTy::<SCALE, LAST_INDEX>::spec_params_wf() {
                    Some($RTy::<SCALE, LAST_INDEX>::spec_element(r))
                } else {
                    None
                }
            }
        }

        impl<const SCALE: $S, const LAST_INDEX: $I> Mapping for $Ty<SCALE, LAST_INDEX> {
            fn forward(l: $RTy<SCALE, LAST_INDEX>) -> Option<$ITy<LAST_INDEX>> {
                Some(l.b)
            }

            fn back(r: $ITy<LAST_INDEX>) -> Option<$RTy<SCALE, LAST_INDEX>> {
                if !$RTy::<SCALE, LAST_INDEX>::params_wf() {
                    return None;
                }
                proof {
                    use_type_invariant(r);
                }
                Some($RTy { b: r })
            }
        }

        impl<const SCALE: $S, const LAST_INDEX: $I> RoundTripLeft for $Ty<SCALE, LAST_INDEX> {
            proof fn round_trip_left(l: $RTy<SCALE, LAST_INDEX>) {
                $RTy::lemma_element_of_bits(l);
            }
        }

        impl<const SCALE: $S, const LAST_INDEX: $I> RoundTripRight for $Ty<SCALE, LAST_INDEX> {
            proof fn round_trip_right(r: $ITy<LAST_INDEX>) {
                $RTy::<SCALE, LAST_INDEX>::lemma_bits_of_element(r);
            }
        }

        impl<const SCALE: $S, const LAST_INDEX: $I> LandsRight for $Ty<SCALE, LAST_INDEX> {
            proof fn lands_right(l: $RTy<SCALE, LAST_INDEX>) {
            }
        }

        impl<const SCALE: $S, const LAST_INDEX: $I> LandsLeft for $Ty<SCALE, LAST_INDEX> {
            proof fn lands_left(r: $ITy<LAST_INDEX>) {
                $RTy::<SCALE, LAST_INDEX>::lemma_bits_of_element(r);
            }
        }

        impl<const SCALE: $S, const LAST_INDEX: $I> TotalForward for $Ty<SCALE, LAST_INDEX> {
            proof fn total_forward(l: $RTy<SCALE, LAST_INDEX>) {
            }
        }

        } // verus!
    };
}

/// Define the signed types for `$V` elements stored in an `$I`, scaled by a
/// `$S`.
macro_rules! define_signed {
    ($V:ident in $I:ident by $S:ident) => {
        paste! {
            define_signed_type!([< Signed $V:upper In $I:upper >], $V, $S, [< $I:upper Max >], $I);

            define_signed_repr!(
                [< Signed $V:upper In $I:upper Repr >],
                [< Signed $V:upper In $I:upper >],
                $V,
                $S,
                [< $I:upper Max >],
                $I
            );
        }
    };
}

define_signed!(i16 in u8 by u16);
define_signed!(i16 in u16 by u16);
define_signed!(i32 in u32 by u16);
define_signed!(i64 in u32 by u16);

verus! {

pub broadcast group group_signed_lemmas {
    SignedI16InU8::group_lemmas,
    SignedI16InU16::group_lemmas,
    SignedI32InU32::group_lemmas,
    SignedI64InU32::group_lemmas,
}

#[cfg(verus_keep_ghost)]
mod spec_tests {
    use super::*;

    /// An element holds the value it was built from.
    proof fn test_element_of_new(v: i32)
        requires
            -134217728 <= v <= 134217724,
            v % 4 == 0,
    {
        broadcast use group_signed_lemmas;

        assert(SignedI32InU32::<4, 67108863>::spec_new(v) matches Some(m) && m@ == v);
    }

    /// An `i64` element holds the value it was built from.
    proof fn test_element_of_new_i64(v: i64)
        requires
            -4294967296 <= v <= 4294963200,
            v % 4096 == 0,
    {
        broadcast use group_signed_lemmas;

        assert(SignedI64InU32::<4096, 2097151>::spec_new(v) matches Some(m) && m@ == v);
    }

    /// Within `i32`, `spec_from_int` agrees with `spec_new`.
    proof fn test_from_int(v: i32) {
        broadcast use group_signed_lemmas;

        let from_int = SignedI32InU32::<4, 67108863>::spec_from_int(v as int);
        assert(from_int == SignedI32InU32::<4, 67108863>::spec_new(v));
    }

    /// Outside `i32`, `spec_from_int` returns `None` instead of wrapping.
    proof fn test_from_int_outside() {
        // As an `i32` this would wrap to 4, which does have an element.
        assert(SignedI32InU32::<4, 67108863>::spec_from_int(0x1_0000_0004) is None);
    }

}

} // verus!
#[cfg(test)]
mod tests {
    use super::*;

    /// Checks an instance against two's complement.
    fn check_u16<const SCALE: u16, const LAST_INDEX: u16>() {
        let modulus = i32::from(LAST_INDEX) + 1;

        // Every multiple in the range is representable, with the expected bit pattern.
        for q in -modulus / 2..modulus / 2 {
            let v = i16::try_from(q * i32::from(SCALE)).unwrap();
            let element = SignedI16InU16::<SCALE, LAST_INDEX>::new(v).unwrap();
            assert_eq!(element.value(), v);
            let bits = SignedI16InU16Repr::<SCALE, LAST_INDEX>::forward(element).unwrap();
            assert_eq!(i32::from(bits.value()), q.rem_euclid(modulus));
            assert_eq!(
                SignedI16InU16Repr::<SCALE, LAST_INDEX>::back(bits),
                Some(element)
            );
        }

        // Nothing else is representable.
        let mut held = 0;
        for v in i16::MIN..=i16::MAX {
            if SignedI16InU16::<SCALE, LAST_INDEX>::new(v).is_some() {
                held += 1;
            }
        }
        assert_eq!(held, modulus);
    }

    /// Each instance holds exactly the multiples in its range, stored as the
    /// two's complement of their quotients.
    #[test]
    fn test_twos_complement() {
        // Every width, unscaled.
        check_u16::<1, 1>();
        check_u16::<1, 3>();
        check_u16::<1, 7>();
        check_u16::<1, 15>();
        check_u16::<1, 31>();
        check_u16::<1, 63>();
        check_u16::<1, 127>();
        check_u16::<1, 255>();
        check_u16::<1, 511>();
        check_u16::<1, 1023>();
        check_u16::<1, 2047>();
        check_u16::<1, 4095>();
        check_u16::<1, 8191>();
        check_u16::<1, 16383>();
        check_u16::<1, 32767>();
        check_u16::<1, 65535>();

        // A pair's offset in seven bits, at each access size.
        check_u16::<4, 127>();
        check_u16::<8, 127>();
        check_u16::<16, 127>();

        // The widest scales, at nine bits and at eight.
        check_u16::<128, 511>();
        check_u16::<256, 255>();
    }

    /// The widest scale whose ends fit the backing type.
    #[test]
    fn test_widest_scale() {
        // An `i16` at nine bits and at eight.
        assert!(SignedI16InU16::<128, 511>::params_wf());
        assert!(!SignedI16InU16::<129, 511>::params_wf());
        assert!(SignedI16InU8::<256, 255>::params_wf());
        assert!(!SignedI16InU8::<257, 255>::params_wf());

        // An `i32` at 26 bits and at 32.
        assert!(SignedI32InU32::<64, 67108863>::params_wf());
        assert!(!SignedI32InU32::<65, 67108863>::params_wf());
        assert!(SignedI32InU32::<1, { u32::MAX }>::params_wf());
        assert!(!SignedI32InU32::<2, { u32::MAX }>::params_wf());

        // An `i64` at 32 bits, where every scale fits.
        assert!(SignedI64InU32::<{ u16::MAX }, { u32::MAX }>::params_wf());
    }

    /// The bits take a power of two values other than one.
    #[test]
    fn test_rejects_count() {
        assert!(!SignedI16InU16::<1, 510>::params_wf());
        assert!(!SignedI16InU16::<1, 5>::params_wf());
        assert!(!SignedI16InU8::<1, 191>::params_wf());
        assert!(!SignedI16InU8::<1, 0>::params_wf());
        assert!(!SignedI32InU32::<1, 3221225471>::params_wf());
        assert!(!SignedI32InU32::<1, 0>::params_wf());
    }
}
