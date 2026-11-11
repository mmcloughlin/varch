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
                    TotalForward,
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
/// `(mask, value)`, its guards, and a `(field, lsb, ty, backing, mask)`
/// tuple per field of the encoding struct, where `ty` is the field's type
/// and `backing` its raw unsigned integer. A guard `(field, lsb, mask,
/// value)` tests a field for a value its type excludes. Each row defines a
/// module
/// holding a marker type that carries the mapping, its executable halves,
/// the four laws that make it a bijection on canonical values and
/// `TotalForward`, and re-exports the marker beside it.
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
            $stem:ident $enc:ident $packing:ident ( $mask:literal, $value:literal )
            guards [ $( ( $gf:ident, $gl:literal, $gm:literal, $gv:literal ) ),* ] {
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

                    closed spec fn spec_forward(enc: types::$enc) -> Option<Word> {
                        Some(Word($value $( | ((enc.$field@ as Uint) << $lsb) )*))
                    }

                    closed spec fn spec_back(w: Word) -> Option<types::$enc> {
                        if (w.0 & $mask) != $value {
                            None
                        } else {
                            match ( $( <$ty>::spec_new(((w.0 >> $lsb) & $fmask) as $backing), )* ) {
                                ( $( Some($field), )* ) => Some(types::$enc { $( $field, )* }),
                                _ => None,
                            }
                        }
                    }
                }

                impl $packing {
                    /// Packing produces a word with the expected fixed bits. No field
                    /// in the word holds a value its type excludes.
                    pub proof fn lemma_fixed_bits(enc: types::$enc)
                        requires
                            enc.wf(),
                        ensures
                            Self::spec_forward(enc) matches Some(w) ==> (w.0 & $mask) == $value
                                $( && ((w.0 >> $gl) & $gm) != $gv )*,
                    {
                        $( let $field = enc.$field@; )*
                        let w = $value $( | (($field as Uint) << $lsb) )*;
                        assert((w & $mask) == $value $( && ((w >> $gl) & $gm) != $gv )*) by (bit_vector)
                            requires
                                w == $value $( | (($field as Uint) << $lsb) )*,
                                $( ($field as Uint) <= $fmask, )*
                                $( ($gf as Uint) != $gv, )*
                        ;
                    }
                }

                impl Mapping for $packing {
                    fn forward(enc: types::$enc) -> Option<Word> {
                        Some(Word($value $( | (Uint::from(enc.$field.value()) << $lsb) )*))
                    }

                    fn back(w: Word) -> Option<types::$enc> {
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
                        $( enc.$field.lemma_new_of_view(); )*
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
                        let bits = w.0;
                        $( <$ty>::lemma_view_of_new(((bits >> $lsb) & $fmask) as $backing); )*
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
                        $( <$ty>::lemma_view_of_new(((w.0 >> $lsb) & $fmask) as $backing); )*
                    }
                }

                impl TotalForward for $packing {
                    proof fn total_forward(enc: types::$enc) {
                    }
                }

                } // verus!
            }
        )+
    };
    (
        $(
            $stem:ident $ir:ident ( $mask:literal, $value:literal ) guards $guards:tt {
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
                    $stem [< Enc $ir >] [< Packing $ir >] ( $mask, $value ) guards $guards { $( $fields )* }
                )+
            );
        }
    };
}
