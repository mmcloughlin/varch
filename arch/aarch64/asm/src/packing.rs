//! The packing mapping between an encoding's fields and the instruction word.
use crate::Word;
use crate::builtins::*;
use crate::generated::packing::for_each_packing;
use crate::generated::types;
use bidir::{LandsLeft, LandsRight, Mapping, RoundTripLeft, RoundTripRight, SpecMapping};
use paste::paste;
use vstd::prelude::*;

/// Implement the packing mapping between an encoding's field struct and
/// the instruction word, for each row of the packing table.
///
/// A row is an encoding's snake-case identifier and IR name, its fixed
/// `(mask, value)`, and a `(field, lsb, ty, backing, mask)` tuple per
/// variable field, where `ty` is the refined `bN` and `backing` its raw
/// unsigned integer. Each row stamps a module holding a marker type that
/// carries the mapping, its executable halves, and the four laws that
/// make it a bijection on canonical values, and re-exports the marker
/// beside it.
///
/// Packing is total: every field is bounded to fit its slot, so the word
/// is always well defined. Unpacking rejects a word whose fixed bits do
/// not match.
macro_rules! packing_impl {
    (
        @build
        $(
            $stem:ident $enc:ident $packing:ident ( $mask:literal, $value:literal ) {
                $( ( $field:ident, $lsb:literal, $ty:ty, $backing:ty, $fmask:literal ), )+
            }
        )+
    ) => {
        $(
            pub use $stem::$packing;

            pub mod $stem {
                use super::*;

                verus! {

                /// The packing mapping between one encoding and the word.
                #[derive(Debug)]
                pub struct $packing;

                impl SpecMapping for $packing {
                    type Left = types::$enc;

                    type Right = Word;

                    open spec fn spec_forward(enc: types::$enc) -> Option<Word> {
                        Some(Word($value $( | ((enc.$field@ as u32) << $lsb) )+))
                    }

                    closed spec fn spec_back(w: Word) -> Option<types::$enc> {
                        if (w.0 & $mask) != $value {
                            None
                        } else {
                            Some(types::$enc {
                                $( $field: <$ty>::spec_from_bits(((w.0 >> $lsb) & $fmask) as $backing), )+
                            })
                        }
                    }
                }

                impl Mapping for $packing {
                    fn forward(enc: types::$enc) -> Option<Word> {
                        Some(Word($value $( | (u32::from(enc.$field.value()) << $lsb) )+))
                    }

                    fn back(w: Word) -> Option<types::$enc> {
                        let bits = w.0;
                        if (bits & $mask) != $value {
                            None
                        } else {
                            $( assert(((bits >> $lsb) & $fmask) <= $fmask) by (bit_vector); )+
                            Some(types::$enc {
                                $( $field: <$ty>::from_bits(((bits >> $lsb) & $fmask) as $backing), )+
                            })
                        }
                    }
                }

                impl RoundTripLeft for $packing {
                    proof fn round_trip_left(enc: types::$enc) {
                        broadcast use crate::builtins::group_umax_lemmas;
                        $( let $field = enc.$field@; )+
                        let w = $value $( | (($field as u32) << $lsb) )+;
                        assert({
                            &&& (w & $mask) == $value
                            $( &&& ((w >> $lsb) & $fmask) == $field as u32 )+
                        }) by (bit_vector)
                            requires
                                w == $value $( | (($field as u32) << $lsb) )+,
                                $( ($field as u32) <= $fmask, )+
                        ;
                    }
                }

                impl RoundTripRight for $packing {
                    proof fn round_trip_right(w: Word) {
                        broadcast use crate::builtins::group_umax_lemmas;
                        let bits = w.0;
                        if (bits & $mask) == $value {
                            assert(
                                $value $( | (((((bits >> $lsb) & $fmask) as $backing) as u32) << $lsb) )+
                                    == bits
                            ) by (bit_vector)
                                requires
                                    (bits & $mask) == $value,
                            ;
                        }
                    }
                }

                impl LandsRight for $packing {
                    proof fn lands_right(enc: types::$enc) {
                    }
                }

                impl LandsLeft for $packing {
                    proof fn lands_left(w: Word) {
                        broadcast use crate::builtins::group_umax_lemmas;
                        let bits = w.0;
                        if (bits & $mask) == $value {
                            assert({
                                $( &&& (((bits >> $lsb) & $fmask) as $backing as u32) <= $fmask )+
                            }) by (bit_vector);
                        }
                    }
                }

                } // verus!
            }
        )+
    };
    (
        $(
            $stem:ident $ir:ident ( $mask:literal, $value:literal ) {
                $( $fields:tt )+
            }
        )+
    ) => {
        // Paste the encoding and mapping type names so the core of the macro
        // can refer to them as plain identifiers.
        paste! {
            packing_impl!(
                @build
                $(
                    $stem [< Enc $ir >] [< Packing $ir >] ( $mask, $value ) { $( $fields )+ }
                )+
            );
        }
    };
}

for_each_packing!(packing_impl);
