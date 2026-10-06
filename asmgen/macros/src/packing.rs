//! The packing mapping between an encoding's fields and the instruction word.

/// Define the `packing` module from the packing table.
#[doc(hidden)]
#[macro_export]
macro_rules! packing_module {
    () => {
        /// The packing mapping between an encoding's fields and the instruction
        /// word.
        pub mod packing {
            use crate::generated::types;
            use crate::{Uint, Word};
            #[cfg(verus_keep_ghost)]
            use $crate::__private::bidir::WellFormed;
            use $crate::__private::{
                bidir::{
                    LandsLeft, LandsRight, Mapping, RoundTripLeft, RoundTripRight, SpecMapping,
                },
                paste::paste,
                prim::*,
                vstd::prelude::*,
            };

            crate::generated::packing::for_each_packing!($crate::packing_impl);
        }
    };
}

/// Implement the packing mapping between an encoding's field struct and
/// the instruction word, for each row of the packing table.
///
/// A row is an encoding's snake-case identifier and IR name, its fixed
/// `(mask, value)`, and a `(field, lsb, ty, backing, mask)` tuple per
/// field of the encoding struct, where `ty` is the field's refined type
/// and `backing` its raw unsigned integer. Each row defines a module
/// holding a marker type that carries the mapping, its executable halves,
/// and the four laws that make it a bijection on canonical values, and
/// re-exports the marker beside it.
///
/// Packing is total: every field is bounded to fit its slot, so the word
/// is always well defined. Unpacking rejects a word whose fixed bits do
/// not match, and one holding a value the field's type excludes: a slot
/// is as wide as the architecture's bound only where the two coincide.
#[doc(hidden)]
#[macro_export]
macro_rules! packing_impl {
    (
        @build
        $(
            $stem:ident $enc:ident $packing:ident ( $mask:literal, $value:literal ) {
                $( ( $field:ident, $lsb:literal, $ty:ty, $backing:ty, $fmask:literal ), )*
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
                        Some(Word($value $( | ((enc.$field@ as Uint) << $lsb) )*))
                    }

                    closed spec fn spec_back(w: Word) -> Option<types::$enc> {
                        if (w.0 & $mask) != $value {
                            None
                        } else {
                            let enc = types::$enc {
                                $( $field: <$ty>::spec_from_bits(((w.0 >> $lsb) & $fmask) as $backing), )*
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
                        broadcast use $crate::__private::prim::group_umax_lemmas;
                        $( let $field = enc.$field@; )*
                        let w = $value $( | (($field as Uint) << $lsb) )*;
                        assert((w & $mask) == $value) by (bit_vector)
                            requires
                                w == $value $( | (($field as Uint) << $lsb) )*,
                                $( ($field as Uint) <= $fmask, )*
                        ;
                    }
                }

                impl Mapping for $packing {
                    fn forward(enc: types::$enc) -> Option<Word> {
                        // `as`, since vstd specifies no `From` from an integer to its own type.
                        Some(Word($value $( | ((enc.$field.value() as Uint) << $lsb) )*))
                    }

                    fn back(w: Word) -> Option<types::$enc> {
                        broadcast use $crate::__private::prim::group_umax_lemmas;
                        let bits = w.0;
                        if (bits & $mask) != $value {
                            None
                        } else {
                            $( assert(((bits >> $lsb) & $fmask) <= $fmask) by (bit_vector); )*
                            Some(types::$enc {
                                $( $field: <$ty>::new(((bits >> $lsb) & $fmask) as $backing)?, )*
                            })
                        }
                    }
                }

                impl RoundTripLeft for $packing {
                    proof fn round_trip_left(enc: types::$enc) {
                        broadcast use $crate::__private::prim::group_umax_lemmas;
                        $( let $field = enc.$field@; )*
                        let w = $value $( | (($field as Uint) << $lsb) )*;
                        assert({
                            &&& (w & $mask) == $value
                            $( &&& ((w >> $lsb) & $fmask) == $field as Uint )*
                        }) by (bit_vector)
                            requires
                                w == $value $( | (($field as Uint) << $lsb) )*,
                                $( ($field as Uint) <= $fmask, )*
                        ;
                    }
                }

                impl RoundTripRight for $packing {
                    proof fn round_trip_right(w: Word) {
                        broadcast use $crate::__private::prim::group_umax_lemmas;
                        let bits = w.0;
                        if (bits & $mask) == $value {
                            assert(
                                $value $( | (((((bits >> $lsb) & $fmask) as $backing) as Uint) << $lsb) )*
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
                $( $fields:tt )*
            }
        )+
    ) => {
        // Paste the encoding and mapping type names so the core of the macro
        // can refer to them as plain identifiers.
        paste! {
            $crate::packing_impl!(
                @build
                $(
                    $stem [< Enc $ir >] [< Packing $ir >] ( $mask, $value ) { $( $fields )* }
                )+
            );
        }
    };
}
