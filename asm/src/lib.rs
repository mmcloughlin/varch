//! AArch64 assembler/disassembler.
#![no_std]
#![forbid(unsafe_code)]

mod generated;
mod imm;
mod regs;
#[cfg(verus_keep_ghost)]
mod spec_tests;

pub use bidir::mapping::{
    LandsLeft, LandsRight, Mapping, RoundTripLeft, RoundTripRight, SpecMapping,
};
pub use bidir::{
    Canonical, ConditionalBijection, DecodeRoundTrip, EncodeCanonical, EncodeRoundTrip,
    EncodeWellFormed, WellFormed,
};
pub use builtins::{U8Max, U16Max};
pub use generated::{builtins, encodings, operands, types};
pub use sem::semantics::Semantics;

use crate::builtins::*;

use generated::decode_tree::{for_each_route_leaf, for_each_route_node};
use generated::packing::for_each_packing;
use generated::table::for_each_inst;
use paste::paste;
use vstd::prelude::*;

verus! {

/// An instruction word.
#[derive(Debug)]
pub struct Word(pub u32);

impl WellFormed for Word {

}

} // verus!
/// Implement the mapping traits for each encoding in terms of the
/// bidsl-generated mappings.
macro_rules! impl_codec {
    ( @build $( $ir:ident $enc:ident $stem:ident ; )+ ) => {
        verus! {
            $(
                impl bidir::SpecMapping<types::$enc> for types::$ir {
                    open spec fn spec_encode(self) -> Option<types::$enc> {
                        paste!(crate::encodings::$stem::[< spec_encdec_ $stem _fwd >])(self)
                    }

                    open spec fn spec_decode(enc: types::$enc) -> Option<Self> {
                        paste!(crate::encodings::$stem::[< spec_encdec_ $stem _back >])(enc)
                    }
                }

                impl bidir::Mapping<types::$enc> for types::$ir {
                    fn encode(self) -> Option<types::$enc> {
                        paste!(crate::encodings::$stem::[< encdec_ $stem _fwd >])(self)
                    }

                    fn decode(enc: types::$enc) -> Option<Self> {
                        paste!(crate::encodings::$stem::[< encdec_ $stem _back >])(enc)
                    }
                }

                impl EncodeRoundTrip<types::$enc> for types::$ir {
                    proof fn round_trip(self) {
                        broadcast use crate::builtins::group_umax_lemmas;
                    }
                }

                impl EncodeCanonical<types::$enc> for types::$ir {
                    proof fn encode_canonical(self) {
                        broadcast use crate::builtins::group_umax_lemmas;
                    }
                }

                impl DecodeRoundTrip<types::$enc> for types::$ir {
                    proof fn canonical_round_trip(enc: types::$enc) {
                        broadcast use crate::builtins::group_umax_lemmas;
                    }
                }

                impl EncodeWellFormed<types::$enc> for types::$ir {
                    proof fn encode_wf(self) {
                        broadcast use crate::builtins::group_umax_lemmas;
                    }
                }
            )+
        }
    };
    ( $( $ir:ident $stem:ident ; )+ ) => {
        // Paste the encoding type name so the core of the macro can refer to it
        // as a plain identifier.
        paste! {
            impl_codec!( @build $( $ir [< Enc $ir >] $stem ; )+ );
        }
    };
}

/// Build the `Fields` sum over the encodings and dispatch `unpack` to the
/// matching encoding's packing mapping.
///
/// `unpack` routes through the verified decode tree: `route` selects a
/// variant, then that encoding's packing mapping reads its fields. The
/// dispatch is proved well-defined -- whenever an encoding accepts a
/// word, it is the variant returned -- by the per-leaf `route` lemmas, so
/// the routing never disagrees with a per-encoding match.
macro_rules! impl_fields {
    ( @build $( $ir:ident $enc:ident $packing:ident $stem:ident ; )+ ) => {
        verus! {
            /// The bit fields of any supported instruction, tagged by encoding.
            ///
            /// A decoding stage between the raw word and the IR: `unpack`
            /// reads a word into the matching variant, and the `Inst` layer
            /// lifts a variant to and from its IR.
            #[derive(Debug)]
            pub enum Fields {
                $( $ir(types::$enc), )+
            }

            impl Fields {
                pub(crate) fn unpack(bits: u32) -> (r: Option<Self>)
                    ensures
                        match r {
                            $(
                                Some(Self::$ir(e)) =>
                                    $packing::spec_back(Word(bits)) == Some(e),
                            )+
                            None => true,
                        },
                        $(
                            $packing::spec_back(Word(bits)).is_some()
                                ==> r matches Some(Self::$ir(_)),
                        )+
                {
                    proof {
                        $(
                            paste!([< lemma_route_ $stem >])(bits);
                        )+
                    }
                    match route(bits) {
                        $(
                            Some(EncodingId::$ir) => match $packing::back(Word(bits)) {
                                Some(e) => Some(Self::$ir(e)),
                                None => None,
                            },
                        )+
                        None => None,
                    }
                }
            }
        }
    };
    ( $( $ir:ident $stem:ident ; )+ ) => {
        // Paste the encoding and mapping type names so the core of the macro
        // can refer to them as plain identifiers.
        paste! {
            impl_fields!( @build $( $ir [< Enc $ir >] [< Packing $ir >] $stem ; )+ );
        }
    };
}

macro_rules! impl_inst {
    ( @build $( $name:ident $enc:ident $packing:ident $stem:ident ; )+ ) => {
        verus! {
            /// An assembled AArch64 instruction in its IR form.
            #[verifier::allow(autoderive_clone_without_spec)]
            #[derive(Debug, Clone, PartialEq, Eq)]
            pub enum Inst {
                $( $name(types::$name), )+
            }

            impl Inst {
                pub open spec fn spec_encode(self) -> Option<u32> {
                    match self {
                        $(
                            Self::$name(x) => {
                                let enc =
                                    <types::$name as bidir::SpecMapping<types::$enc>>::spec_encode(
                                        x,
                                    );
                                match enc {
                                    Some(e) => match $packing::spec_forward(e) {
                                        Some(w) => Some(w.0),
                                        None => None,
                                    },
                                    None => None,
                                }
                            },
                        )+
                    }
                }

                /// Encode this instruction to its 32-bit word.
                pub fn encode(self) -> Option<u32>
                    returns
                        self.spec_encode(),
                {
                    match self {
                        $(
                            Self::$name(x) => {
                                let e =
                                    <types::$name as bidir::Mapping<types::$enc>>::encode(x)?;
                                Some($packing::forward(e)?.0)
                            },
                        )+
                    }
                }

                /// Decode a 32-bit word into an instruction.
                pub fn decode(bits: u32) -> Option<Self> {
                    match Fields::unpack(bits)? {
                        $(
                            Fields::$name(e) => Some(Self::$name(
                                <types::$name as bidir::Mapping<types::$enc>>::decode(e)?,
                            )),
                        )+
                    }
                }
            }
        }
    };
    ( $( $name:ident $stem:ident ; )+ ) => {
        // Paste the encoding and mapping type names so the core of the macro
        // can refer to them as plain identifiers.
        paste! {
            impl_inst!( @build $( $name [< Enc $name >] [< Packing $name >] $stem ; )+ );
        }
    };
}

/// Implement the packing mapping between an encoding's field struct and
/// the instruction word, for each row of the packing table.
///
/// A row is an encoding's IR name, its fixed `(mask, value)`, and a
/// `(field, lsb, ty, backing, mask)` tuple per variable field, where `ty`
/// is the refined `bN` and `backing` its raw unsigned integer. Each row
/// stamps a marker type carrying the mapping, its executable halves, and
/// the four laws that make it a bijection on canonical values.
///
/// Packing is total: every field is bounded to fit its slot, so the word
/// is always well defined. Unpacking rejects a word whose fixed bits do
/// not match.
macro_rules! packing_impl {
    (
        @build
        $(
            $enc:ident $packing:ident ( $mask:literal, $value:literal ) {
                $( ( $field:ident, $lsb:literal, $ty:ty, $backing:ty, $fmask:literal ), )+
            }
        )+
    ) => {
        verus! {
            $(
                /// The packing mapping between one encoding and the word.
                #[derive(Debug)]
                pub struct $packing;

                impl SpecMapping for $packing {
                    type Left = types::$enc;

                    type Right = Word;

                    open spec fn spec_forward(enc: types::$enc) -> Option<Word> {
                        Some(Word($value $( | ((enc.$field@ as u32) << $lsb) )+))
                    }

                    open spec fn spec_back(w: Word) -> Option<types::$enc> {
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
            )+
        }
    };
    (
        $(
            $ir:ident ( $mask:literal, $value:literal ) {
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
                    [< Enc $ir >] [< Packing $ir >] ( $mask, $value ) { $( $fields )+ }
                )+
            );
        }
    };
}

/// Implement the `EncodingId` enum and the per-leaf decode-tree
/// `route` lemmas from the leaf table.
///
/// A row is the encoding's IR name, the lemma name to stamp, its fixed
/// `(mask, value)`, and one step per node on its routing path: the taken
/// edge's guard terms and the excluded sibling edges' term lists, a term
/// `(field, lsb, mask, value)` pinning one discriminator field. The
/// lemma name is supplied whole because a proof function name cannot be
/// pasted from parts inside `verus!`.
///
/// The lemma proves any word the encoding accepts routes to its leaf:
/// one bit-vector assert establishes every taken guard and refutes
/// every sibling guard, and the open `spec_route` then folds down the
/// path to the leaf's `EncodingId`.
macro_rules! route_lemma_impl {
    (
        $(
            $ir:ident $lemma:ident ( $mask:literal, $value:literal ) {
                $(
                    {
                        take [ $( ( $tf:ident, $tl:literal, $tm:literal, $tv:literal ) ),+ ]
                        not [ $( [ $( ( $sf:ident, $sl:literal, $sm:literal, $sv:literal ) ),+ ] ),* $(,)? ]
                    }
                )+
            }
        )+
    ) => {
        verus! {
            /// Identifies the supported encoding a word decodes to.
            pub(crate) enum EncodingId {
                $( $ir, )+
            }

            $(
                pub(crate) proof fn $lemma(bits: u32)
                    ensures
                        (bits & $mask) == $value ==> spec_route(bits) == Some(EncodingId::$ir),
                {
                    if (bits & $mask) == $value {
                        assert(
                            $(
                                $( ((bits >> $tl) & $tm) == $tv )&&+
                                $( && !( $( ((bits >> $sl) & $sm) == $sv )&&+ ) )*
                            )&&+
                        ) by (bit_vector)
                            requires
                                (bits & $mask) == $value,
                        ;
                        assert(spec_route(bits) == Some(EncodingId::$ir));
                    }
                }
            )+
        }
    };
}

/// The expression a route edge dispatches to: the child node's route
/// function applied to the word, or the leaf's `EncodingId`. The route
/// function is named `<prefix><name>`, the prefix selecting the spec or
/// exec twin.
///
/// The prefix and word identifiers are threaded in from
/// `route_node_impl!` so they resolve to the route function it binds.
macro_rules! route_child {
    ($prefix:ident, $bits:ident, (region $name:ident)) => {
        paste!([< $prefix $name >])($bits)
    };
    ($prefix:ident, $bits:ident, (leaf $ir:ident)) => {
        Some(EncodingId::$ir)
    };
}

/// Implement the decode-tree `route` functions from the node table.
///
/// A row is a node's name and its edges, an edge being its guard terms
/// `(field, lsb, mask, value)` and the child it selects.
///
/// Each row stamps a spec route function and an exec twin proved to
/// return it, both the same if-chain over the edge guards with `None`
/// when no guard matches.
///
/// The reserved `root` row stamps the `route` and `spec_route` entry
/// points; every other row pastes its name into `route_<name>` and
/// `spec_route_<name>`, which is also how region edges resolve their
/// child calls.
macro_rules! route_node_impl {
    (
        @node $exec:ident, $spec:ident {
            $( [ $( ( $f:ident, $lsb:literal, $m:literal, $v:literal ) ),+ ] => $child:tt ; )+
        }
    ) => {
        verus! {
            spec fn $spec(bits: u32) -> Option<EncodingId> {
                $(
                    if $( ((bits >> $lsb) & $m) == $v )&&+ {
                        route_child!(spec_route_, bits, $child)
                    } else
                )+
                { None }
            }

            pub(crate) fn $exec(bits: u32) -> Option<EncodingId>
                returns
                    $spec(bits),
            {
                $(
                    if $( ((bits >> $lsb) & $m) == $v )&&+ {
                        route_child!(route_, bits, $child)
                    } else
                )+
                { None }
            }
        }
    };
    (
        root { $( $redge:tt )* }
        $( $name:ident { $( $edge:tt )* } )*
    ) => {
        route_node_impl! { @node route, spec_route { $( $redge )* } }
        $(
            paste! {
                route_node_impl! {
                    @node [< route_ $name >], [< spec_route_ $name >] { $( $edge )* }
                }
            }
        )*
    };
}

for_each_inst!(impl_fields);
for_each_inst!(impl_codec);
for_each_inst!(impl_inst);
for_each_packing!(packing_impl);
for_each_route_node!(route_node_impl);
for_each_route_leaf!(route_lemma_impl);
