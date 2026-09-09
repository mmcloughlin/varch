//! AArch64 assembler/disassembler.
#![no_std]
#![forbid(unsafe_code)]

mod generated;
mod imm;
mod regs;
#[cfg(verus_keep_ghost)]
mod spec_tests;

pub use bidir::{
    Canonical, ConditionalBijection, DecodeRoundTrip, EncodeCanonical, EncodeRoundTrip,
    EncodeWellFormed, Mapping, SpecMapping, WellFormed,
};
pub use builtins::{U8Max, U16Max};
pub use generated::{builtins, encodings, operands, types};
pub use sem::semantics::Semantics;

use crate::builtins::*;

use generated::codec::for_each_codec;
use generated::decode_tree::{for_each_route_leaf, for_each_route_node};
use generated::table::for_each_inst;
use paste::paste;
use vstd::prelude::*;

verus! {

/// An instruction word.
#[derive(Debug)]
pub struct Word(pub u32);

impl Canonical for Word {

}

impl WellFormed for Word {

}

} // verus!
/// Implement the mapping traits for each encoding in terms of the
/// bidsl-generated mappings.
macro_rules! impl_codec {
    ( @build $( $ir:ident $enc:ident $stem:ident ; )+ ) => {
        verus! {
            $(
                impl SpecMapping<types::$enc> for types::$ir {
                    open spec fn spec_encode(self) -> Option<types::$enc> {
                        paste!(crate::encodings::$stem::[< spec_encdec_ $stem _fwd >])(self)
                    }

                    open spec fn spec_decode(enc: types::$enc) -> Option<Self> {
                        paste!(crate::encodings::$stem::[< spec_encdec_ $stem _back >])(enc)
                    }
                }

                impl Mapping<types::$enc> for types::$ir {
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

/// Build the `Fields` sum over the encodings and dispatch `pack`/`unpack`
/// to the matching encoding struct.
///
/// `unpack` routes through the verified decode tree: `route` selects a
/// variant, then that encoding's verified `unpack` reads its fields. The
/// dispatch is proved well-defined -- whenever an encoding accepts a
/// word, it is the variant returned -- by the per-leaf `route` lemmas, so
/// the routing never disagrees with a per-encoding match.
macro_rules! impl_fields {
    ( @build $( $ir:ident $enc:ident $stem:ident ; )+ ) => {
        verus! {
            /// The bit fields of any supported instruction, tagged by encoding.
            ///
            /// A decoding stage between the raw word and the IR: `unpack`
            /// reads a word into the matching variant and `pack` reassembles
            /// the word; the `Inst` layer lifts a variant to and from its IR.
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
                                    types::$enc::spec_unpack(bits) == Some(e),
                            )+
                            None => true,
                        },
                        $(
                            types::$enc::spec_unpack(bits).is_some()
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
                            Some(EncodingId::$ir) => match types::$enc::unpack(bits) {
                                Some(e) => Some(Self::$ir(e)),
                                None => None,
                            },
                        )+
                        None => None,
                    }
                }

                pub open spec fn spec_pack(&self) -> u32 {
                    match self {
                        $( Self::$ir(e) => e.spec_pack(), )+
                    }
                }

                pub(crate) fn pack(&self) -> u32
                    returns
                        (*self).spec_pack(),
                {
                    match self {
                        $( Self::$ir(e) => e.pack(), )+
                    }
                }
            }
        }
    };
    ( $( $ir:ident $stem:ident ; )+ ) => {
        // Paste the encoding type name so the core of the macro can refer to it
        // as a plain identifier.
        paste! {
            impl_fields!( @build $( $ir [< Enc $ir >] $stem ; )+ );
        }
    };
}

macro_rules! impl_inst {
    ( @build $( $name:ident $enc:ident $stem:ident ; )+ ) => {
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
                                    <types::$name as SpecMapping<types::$enc>>::spec_encode(x);
                                match enc {
                                    Some(e) => Some(Fields::$name(e).spec_pack()),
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
                            Self::$name(x) => Some(
                                Fields::$name(
                                    <types::$name as Mapping<types::$enc>>::encode(x)?,
                                )
                                .pack(),
                            ),
                        )+
                    }
                }

                /// Decode a 32-bit word into an instruction.
                pub fn decode(bits: u32) -> Option<Self> {
                    match Fields::unpack(bits)? {
                        $(
                            Fields::$name(e) => Some(Self::$name(
                                <types::$name as Mapping<types::$enc>>::decode(e)?,
                            )),
                        )+
                    }
                }
            }
        }
    };
    ( $( $name:ident $stem:ident ; )+ ) => {
        // Paste the encoding type name so the core of the macro can refer to it
        // as a plain identifier.
        paste! {
            impl_inst!( @build $( $name [< Enc $name >] $stem ; )+ );
        }
    };
}

/// Implement the verified `u32` <-> encoding-struct bit codec for each row
/// of the codec table.
///
/// A row is an encoding type, its fixed `(mask, value)`, and a `(field,
/// lsb, ty, backing, mask)` tuple per variable field, where `ty` is the
/// refined `bN` and `backing` its raw unsigned integer. The exec
/// `pack`/`unpack` are proved to agree with their specs and to round-trip.
macro_rules! codec_impl {
    (
        $(
            $enc:ident ( $mask:literal, $value:literal ) {
                $( ( $field:ident, $lsb:literal, $ty:ty, $backing:ty, $fmask:literal ), )+
            }
        )+
    ) => {
        verus! {
            $(
                impl crate::types::$enc {
                    pub open spec fn spec_pack(self) -> u32 {
                        $value $( | ((self.$field@ as u32) << $lsb) )+
                    }

                    pub open spec fn spec_unpack(bits: u32) -> Option<Self> {
                        if (bits & $mask) != $value {
                            None
                        } else {
                            Some(Self {
                                $( $field: <$ty>::spec_from_bits(((bits >> $lsb) & $fmask) as $backing), )+
                            })
                        }
                    }

                    pub(crate) fn unpack(bits: u32) -> Option<Self>
                        returns
                            Self::spec_unpack(bits),
                    {
                        if (bits & $mask) != $value {
                            None
                        } else {
                            $( assert(((bits >> $lsb) & $fmask) <= $fmask) by (bit_vector); )+
                            Some(Self {
                                $( $field: <$ty>::from_bits(((bits >> $lsb) & $fmask) as $backing), )+
                            })
                        }
                    }

                    pub(crate) fn pack(&self) -> u32
                        returns
                            (*self).spec_pack(),
                    {
                        $value $( | (u32::from(self.$field.value()) << $lsb) )+
                    }

                    proof fn lemma_enc_side(bits: u32)
                        ensures
                            Self::spec_unpack(bits) matches Some(f) ==> f.spec_pack() == bits,
                    {
                        broadcast use crate::builtins::group_umax_lemmas;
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

                impl SpecMapping<Word> for crate::types::$enc {
                    open spec fn spec_encode(self) -> Option<Word> {
                        if self.wf() {
                            Some(Word(self.spec_pack()))
                        } else {
                            None
                        }
                    }

                    open spec fn spec_decode(enc: Word) -> Option<Self> {
                        Self::spec_unpack(enc.0)
                    }
                }

                impl EncodeRoundTrip<Word> for crate::types::$enc {
                    proof fn round_trip(self) {
                        broadcast use crate::builtins::group_umax_lemmas;
                        if self.wf() {
                            $( let $field = self.$field@; )+
                            let w = self.spec_pack();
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
                }

                impl EncodeCanonical<Word> for crate::types::$enc {
                    proof fn encode_canonical(self) {
                    }
                }

                impl EncodeWellFormed<Word> for crate::types::$enc {
                    proof fn encode_wf(self) {
                    }
                }

                impl DecodeRoundTrip<Word> for crate::types::$enc {
                    proof fn canonical_round_trip(enc: Word) {
                        broadcast use crate::builtins::group_umax_lemmas;
                        let w = enc.0;
                        Self::lemma_enc_side(w);
                        if (w & $mask) == $value {
                            assert({
                                $( &&& (((w >> $lsb) & $fmask) as $backing as u32) <= $fmask )+
                            }) by (bit_vector);
                        }
                    }
                }
            )+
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
for_each_codec!(codec_impl);
for_each_route_node!(route_node_impl);
for_each_route_leaf!(route_lemma_impl);
