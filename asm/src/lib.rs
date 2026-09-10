//! AArch64 assembler/disassembler.
#![no_std]
#![forbid(unsafe_code)]

mod generated;
mod imm;
pub mod packing;
mod regs;
#[cfg(verus_keep_ghost)]
mod spec_tests;

pub use bidir::{
    LandsLeft, LandsRight, Mapping, RoundTripLeft, RoundTripRight, SpecMapping, WellFormed,
};
pub use builtins::{U8Max, U16Max};
pub use generated::{builtins, encodings, operands, types};
pub use sem::semantics::Semantics;

use generated::decode_tree::{for_each_route_leaf, for_each_route_node};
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
                                    crate::packing::$packing::spec_back(Word(bits)) == Some(e),
                            )+
                            None => true,
                        },
                        $(
                            crate::packing::$packing::spec_back(Word(bits)).is_some()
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
                            Some(EncodingId::$ir) => match crate::packing::$packing::back(Word(bits)) {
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
    ( @build $( $name:ident $packing:ident $encdec:ident $stem:ident ; )+ ) => {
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
                                match crate::encodings::$stem::$encdec::spec_forward(x) {
                                    Some(e) => match crate::packing::$packing::spec_forward(e) {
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
                                let e = crate::encodings::$stem::$encdec::forward(x)?;
                                Some(crate::packing::$packing::forward(e)?.0)
                            },
                        )+
                    }
                }

                /// Decode a 32-bit word into an instruction.
                pub fn decode(bits: u32) -> Option<Self> {
                    match Fields::unpack(bits)? {
                        $(
                            Fields::$name(e) => Some(Self::$name(crate::encodings::$stem::$encdec::back(e)?)),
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
            impl_inst!(
                @build
                $( $name [< Packing $name >] [< Encdec $name >] $stem ; )+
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
for_each_inst!(impl_inst);
for_each_route_node!(route_node_impl);
for_each_route_leaf!(route_lemma_impl);
