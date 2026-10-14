//! Bitwise split mapping between a bits value and high and low parts.
//!
//! The backwards mapping is bitwise concatenation.

/// Define the bitwise split mapping `$Ty`.
///
/// The split maps between a whole bits type `$W` and its high and low parts, of
/// types `$H` and `$L`.
#[macro_export]
macro_rules! define_split {
    ($vis:vis $Ty:ident, $W:ident, $H:ident, $L:ident) => {
        const _: () = assert!(
            <$H>::modulus().is_power_of_two() && <$L>::modulus().is_power_of_two(),
            "a split's parts are bit fields",
        );

        ::vstd::prelude::verus! {

        #[doc = concat!(
            "The mapping between a `", stringify!($W), "` and its high `", stringify!($H),
            "` and low `", stringify!($L), "` parts."
        )]
        #[derive(Debug)]
        $vis struct $Ty;

        impl ::bidir::SpecMapping for $Ty {
            type Left = $W;

            type Right = ($H, $L);

            open spec fn spec_forward(w: $W) -> Option<($H, $L)> {
                let v = w@ as nat;
                match (<$H>::spec_new((v / <$L>::modulus() as nat) as _), <$L>::spec_new((v % <$L>::modulus() as nat) as _)) {
                    (Some(high), Some(low)) => Some((high, low)),
                    _ => None,
                }
            }

            open spec fn spec_back(parts: ($H, $L)) -> Option<$W> {
                let (high, low) = parts;
                <$W>::spec_new((high@ as nat * <$L>::modulus() as nat + low@ as nat) as _)
            }
        }

        impl ::bidir::Mapping for $Ty {
            fn forward(w: $W) -> Option<($H, $L)> {
                let v = u64::from(w.value());
                let high = <$H>::new((v / <$L>::modulus()).try_into().ok()?)?;
                let low = <$L>::new((v % <$L>::modulus()).try_into().ok()?)?;
                Some((high, low))
            }

            fn back(parts: ($H, $L)) -> Option<$W> {
                let (high, low) = parts;
                let v = u64::from(high.value()) * <$L>::modulus() + u64::from(low.value());
                <$W>::new(v.try_into().ok()?)
            }
        }

        impl ::bidir::RoundTripLeft for $Ty {
            proof fn round_trip_left(w: $W) {
                broadcast use $crate::group_umax_lemmas;
                ::vstd::arithmetic::div_mod::lemma_fundamental_div_mod(w@ as int, <$L>::modulus() as int);
                ::vstd::arithmetic::div_mod::lemma_mod_bound(w@ as int, <$L>::modulus() as int);
            }
        }

        impl ::bidir::RoundTripRight for $Ty {
            proof fn round_trip_right(parts: ($H, $L)) {
                broadcast use $crate::group_umax_lemmas;
                let (high, low) = parts;
                ::vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
                    high@ as int * <$L>::modulus() as int + low@ as int,
                    <$L>::modulus() as int,
                    high@ as int,
                    low@ as int,
                );
            }
        }

        impl ::bidir::LandsRight for $Ty {
            proof fn lands_right(w: $W) {
                broadcast use $crate::group_umax_lemmas;
            }
        }

        impl ::bidir::LandsLeft for $Ty {
            proof fn lands_left(parts: ($H, $L)) {
                broadcast use $crate::group_umax_lemmas;
            }
        }

        impl ::bidir::TotalForward for $Ty {
            proof fn total_forward(w: $W) {
                ::vstd::arithmetic::div_mod::lemma_fundamental_div_mod(w@ as int, <$L>::modulus() as int);
                ::vstd::arithmetic::div_mod::lemma_mod_bound(w@ as int, <$L>::modulus() as int);
            }
        }

        impl ::bidir::TotalBackward for $Ty {
            proof fn total_backward(parts: ($H, $L)) {
                let (high, low) = parts;
                ::vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
                    high@ as int * <$L>::modulus() as int + low@ as int,
                    <$L>::modulus() as int,
                    high@ as int,
                    low@ as int,
                );
            }
        }

        // The mapping prefers every value, so both stability properties hold:
        // at the right by its own round trip, and at the left trivially.
        impl<M1: ::bidir::SpecMapping<Right = $W>> ::bidir::then::StableAtRight<M1> for $Ty {
            proof fn stable_at_right(m: $W) {
                <$Ty as ::bidir::RoundTripLeft>::round_trip_left(m);
            }
        }

        impl<M1: ::bidir::SpecMapping<Right = $W>> ::bidir::then::StableAtLeft<M1> for $Ty {
            proof fn stable_at_left(m: $W) {
            }
        }

        } // verus!
    };
}

// Test module compiled under Verus so that the Split type instances are
// verified.
#[cfg(any(test, verus_keep_ghost))]
mod tests {
    use crate::{SignedI32InU32, SignedI32InU32Repr, b1, b2, b3, b5, b6, b9, b16, b19, b21, b32};
    use bidir::then::Then;
    use bidir::{Mapping, assert_bijection, assert_total_backward, assert_total_forward};
    #[cfg(verus_keep_ghost)]
    use vstd::prelude::*;

    define_split!(Split19x2, b21, b19, b2);
    define_split!(Split1x5, b6, b1, b5);
    define_split!(Split6x3, b9, b6, b3);
    define_split!(Split16x16, b32, b16, b16);

    type Offset = Then<SignedI32InU32Repr<1, 2097151>, Split19x2>;

    // Each instance is a bijection, total both ways, and the offset's composite too.
    const _: () = assert_bijection::<Offset, _, _>();
    const _: () = assert_total_forward::<Offset>();
    const _: () = assert_total_backward::<Split19x2>();
    const _: () = assert_bijection::<Split1x5, _, _>();
    const _: () = assert_total_forward::<Split1x5>();
    const _: () = assert_total_backward::<Split1x5>();
    const _: () = assert_bijection::<Split6x3, _, _>();
    const _: () = assert_total_forward::<Split6x3>();
    const _: () = assert_total_backward::<Split6x3>();
    const _: () = assert_bijection::<Split16x16, _, _>();
    const _: () = assert_total_forward::<Split16x16>();
    const _: () = assert_total_backward::<Split16x16>();

    /// The values of the two fields holding the offset `v`.
    fn split_offset(v: i32) -> (u32, u8) {
        let (high, low) = Offset::forward(SignedI32InU32::new(v).unwrap()).unwrap();
        (high.value(), low.value())
    }

    /// An offset splits into the high and low bits of its two's complement,
    /// and joins back.
    #[test]
    fn test_signed_offset_edges() {
        assert_eq!(split_offset(0), (0, 0));
        assert_eq!(split_offset(1), (0, 1));
        assert_eq!(split_offset(4), (1, 0));
        assert_eq!(split_offset(5), (1, 1));
        assert_eq!(split_offset(-1), (0x7ffff, 3));
        assert_eq!(split_offset(-(1 << 20)), (0x40000, 0));
        assert_eq!(split_offset((1 << 20) - 1), (0x3ffff, 3));
        for v in [0, 1, 4, 5, -1, -(1 << 20), (1 << 20) - 1] {
            let fields = Offset::forward(SignedI32InU32::new(v).unwrap()).unwrap();
            assert_eq!(Offset::back(fields).unwrap().value(), v);
        }
    }

    /// Every field splits into its high bit and its low five bits, and joins
    /// back.
    #[test]
    fn test_byte_exhaustive() {
        for v in 0..64u8 {
            let (high, low) = Split1x5::forward(b6::new(v).unwrap()).unwrap();
            assert_eq!((high.value(), low.value()), (v >> 5, v & 0x1f));
            assert_eq!(Split1x5::back((high, low)).unwrap().value(), v);
        }
    }

    /// Every field splits into its high six bits and its low three bits, and
    /// joins back.
    #[test]
    fn test_halfword_exhaustive() {
        for v in 0..512u16 {
            let (high, low) = Split6x3::forward(b9::new(v).unwrap()).unwrap();
            assert_eq!(
                (u16::from(high.value()), u16::from(low.value())),
                (v >> 3, v & 0x7)
            );
            assert_eq!(Split6x3::back((high, low)).unwrap().value(), v);
        }
    }

    /// The largest word splits into the largest halves and joins back.
    #[test]
    fn test_word_edges() {
        let (high, low) = Split16x16::forward(b32::new(u32::MAX).unwrap()).unwrap();
        assert_eq!((high.value(), low.value()), (u16::MAX, u16::MAX));
        assert_eq!(Split16x16::back((high, low)).unwrap().value(), u32::MAX);
        let (high, low) = Split16x16::forward(b32::new(0x1_0000).unwrap()).unwrap();
        assert_eq!((high.value(), low.value()), (1, 0));
    }
}
