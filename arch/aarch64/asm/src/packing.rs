//! The packing mapping between an encoding's fields and the instruction word.
use crate::Word;
use crate::generated::packing::for_each_packing;
use crate::generated::types;
#[cfg(verus_keep_ghost)]
use bidir::WellFormed;
use bidir::{LandsLeft, LandsRight, Mapping, RoundTripLeft, RoundTripRight, SpecMapping};
use paste::paste;
use prim::*;
use vstd::prelude::*;

/// Implement the packing mapping between an encoding's field struct and
/// the instruction word, for each row of the packing table.
///
/// A row is an encoding's snake-case identifier and IR name, its fixed
/// `(mask, value)`, and a `(field, lsb, ty, backing, mask)` tuple per
/// variable field, where `ty` is the field's refined type and `backing`
/// its raw unsigned integer. Each row stamps a module holding a marker
/// type that carries the mapping, its executable halves, and the four
/// laws that make it a bijection on canonical values, and re-exports the
/// marker beside it.
///
/// Packing is total: every field is bounded to fit its slot, so the word
/// is always well defined. Unpacking rejects a word whose fixed bits do
/// not match, and one holding a value the field's type excludes: a slot
/// is as wide as the architecture's bound only where the two coincide.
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
                            let enc = types::$enc {
                                $( $field: <$ty>::spec_from_bits(((w.0 >> $lsb) & $fmask) as $backing), )+
                            };
                            if enc.wf() { Some(enc) } else { None }
                        }
                    }
                }

                impl $packing {
                    /// Packing produces a word with the expected fixed bits.
                    pub proof fn lemma_fixed_bits(enc: types::$enc)
                        requires
                            enc.wf(),
                        ensures
                            Self::spec_forward(enc) matches Some(w) ==> (w.0 & $mask) == $value,
                    {
                        broadcast use prim::group_umax_lemmas;
                        $( let $field = enc.$field@; )+
                        let w = $value $( | (($field as u32) << $lsb) )+;
                        assert((w & $mask) == $value) by (bit_vector)
                            requires
                                w == $value $( | (($field as u32) << $lsb) )+,
                                $( ($field as u32) <= $fmask, )+
                        ;
                    }
                }

                impl Mapping for $packing {
                    fn forward(enc: types::$enc) -> Option<Word> {
                        Some(Word($value $( | (u32::from(enc.$field.value()) << $lsb) )+))
                    }

                    fn back(w: Word) -> Option<types::$enc> {
                        broadcast use prim::group_umax_lemmas;
                        let bits = w.0;
                        if (bits & $mask) != $value {
                            None
                        } else {
                            $( assert(((bits >> $lsb) & $fmask) <= $fmask) by (bit_vector); )+
                            Some(types::$enc {
                                $( $field: <$ty>::new(((bits >> $lsb) & $fmask) as $backing)?, )+
                            })
                        }
                    }
                }

                impl RoundTripLeft for $packing {
                    proof fn round_trip_left(enc: types::$enc) {
                        broadcast use prim::group_umax_lemmas;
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
                        broadcast use prim::group_umax_lemmas;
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
