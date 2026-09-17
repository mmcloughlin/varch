//! The decode tree: the encoding fields a word unpacks to.
use crate::generated::decode_tree::{for_each_route_leaf, for_each_route_node};
use crate::generated::table::for_each_inst;
use crate::{Fields, Word};
use bidir::Mapping;
#[cfg(verus_keep_ghost)]
use bidir::SpecMapping;
use paste::paste;
use vstd::prelude::*;

/// Implement the per-leaf decode-tree `unpack` lemmas from the leaf table.
///
/// A row is the encoding's IR name, the lemma name to stamp, its fixed
/// `(mask, value)`, and one step per node on its routing path: the taken
/// edge's guard terms and the excluded sibling edges' term lists, a term
/// `(field, lsb, mask, value)` pinning one discriminator field. The
/// lemma name is supplied whole because a proof function name cannot be
/// pasted from parts inside `verus!`.
///
/// The lemma proves any word the encoding accepts unpacks as that
/// encoding does: one bit-vector assert establishes every taken guard and
/// refutes every sibling guard, and `spec_unpack` then folds down the path
/// to the leaf.
macro_rules! route_lemma_impl {
    (
        @build
        $(
            $ir:ident $packing:ident $lemma:ident ( $mask:literal, $value:literal ) {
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
            $(
                pub(crate) proof fn $lemma(bits: u32)
                    ensures
                        (bits & $mask) == $value ==> spec_unpack(bits)
                            == match crate::packing::$packing::spec_back(Word(bits)) {
                                Some(e) => Some(Fields::$ir(e)),
                                None => None,
                            },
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
                    }
                }
            )+
        }
    };
    (
        $(
            $ir:ident $lemma:ident ( $mask:literal, $value:literal ) { $( $steps:tt )+ }
        )+
    ) => {
        // Paste the mapping type name so the core of the macro can refer to it
        // as a plain identifier.
        paste! {
            route_lemma_impl!(
                @build
                $( $ir [< Packing $ir >] $lemma ( $mask, $value ) { $( $steps )+ } )+
            );
        }
    };
}

/// The expression a route edge dispatches to: the child node's unpacking
/// applied to the word, or the leaf encoding's packing mapping read
/// backwards and lifted into the fields sum.
///
/// A node's unpacking is named `<prefix><name>`, the prefix selecting the
/// spec or exec twin. A leaf reaches the same twin through the mapping's
/// own pair of methods, which do not share a stem, so the method name is
/// threaded in beside the prefix.
macro_rules! route_child {
    ($prefix:ident, $method:ident, $bits:ident, (region $name:ident)) => {
        paste!([< $prefix $name >])($bits)
    };
    ($prefix:ident, $method:ident, $bits:ident, (leaf $ir:ident)) => {
        match paste!(crate::packing::[< Packing $ir >]::$method)(Word($bits)) {
            Some(e) => Some(Fields::$ir(e)),
            None => None,
        }
    };
}

/// Implement the decode-tree `unpack` functions from the node table.
///
/// A row is a node's name, its region children and its edges, an edge
/// being its guard terms `(field, lsb, mask, value)` and the child it
/// selects. Only the edges are read here.
///
/// Each row stamps a spec unpacking and an exec twin proved to return it,
/// both the same if-chain over the edge guards with `None` when no guard
/// matches.
///
/// The reserved `root` row stamps the `unpack` and `spec_unpack` entry
/// points; every other row pastes its name into `unpack_<name>` and
/// `spec_unpack_<name>`, which is also how region edges resolve their
/// child calls.
macro_rules! route_node_impl {
    (
        @node $exec:ident, $spec:ident {
            $( [ $( ( $f:ident, $lsb:literal, $m:literal, $v:literal ) ),+ ] => $child:tt ; )+
        }
    ) => {
        verus! {
            pub(crate) closed spec fn $spec(bits: u32) -> Option<Fields> {
                $(
                    if $( ((bits >> $lsb) & $m) == $v )&&+ {
                        route_child!(spec_unpack_, spec_back, bits, $child)
                    } else
                )+
                { None }
            }

            pub(crate) fn $exec(bits: u32) -> Option<Fields>
                returns
                    $spec(bits),
            {
                $(
                    if $( ((bits >> $lsb) & $m) == $v )&&+ {
                        route_child!(unpack_, back, bits, $child)
                    } else
                )+
                { None }
            }
        }
    };
    (
        root regions [ $( $_rchild:ident )* ] { $( $redge:tt )* }
        $( $name:ident regions [ $( $_child:ident )* ] { $( $edge:tt )* } )*
    ) => {
        route_node_impl! { @node unpack, spec_unpack { $( $redge )* } }
        $(
            paste! {
                route_node_impl! {
                    @node [< unpack_ $name >], [< spec_unpack_ $name >] { $( $edge )* }
                }
            }
        )*
    };
}

for_each_route_node!(route_node_impl);
for_each_route_leaf!(route_lemma_impl);

/// Build `unpacks_to` over the fields sum.
macro_rules! unpacks_to_impl {
    ( @build $( $ir:ident $packing:ident ; )+ ) => {
        verus! {
            /// Reports whether `bits` unpacks to `f` at the packing mapping
            /// of `f`'s own encoding.
            pub(crate) open spec fn unpacks_to(bits: u32, f: Fields) -> bool {
                match f {
                    $(
                        Fields::$ir(e) =>
                            crate::packing::$packing::spec_back(Word(bits)) == Some(e),
                    )+
                }
            }
        }
    };
    ( $( $ir:ident $_stem:ident ; )+ ) => {
        // Paste the mapping type name so the core of the macro can refer to it
        // as a plain identifier.
        paste! {
            unpacks_to_impl!( @build $( $ir [< Packing $ir >] ; )+ );
        }
    };
}

for_each_inst!(unpacks_to_impl);

/// Implement the provenance lemma for each node of the decode tree.
///
/// The root-level `lemma_unpacks_to` proves that if `spec_unpack` produces
/// `Fields` for a word, then `unpacks_to` holds. That is, the fields the
/// tree unpacks a word to are what that encoding's own packing mapping
/// reads back from the same word. A mapping over the fields sum cites it
/// to reason about the decode direction.
///
/// Each node's lemma says the same of its own unpacking, citing the lemmas
/// of its region children, so the root is proved one level at a time. A
/// leaf needs no citation, since the tree's unpacking at a leaf is that
/// packing mapping read backwards.
macro_rules! unpacks_to_lemma_impl {
    ( @node $lemma:ident, $spec:ident, [ $( $child:ident )* ] ) => {
        verus! {
            pub(crate) proof fn $lemma(bits: u32)
                ensures
                    $spec(bits) matches Some(f) ==> unpacks_to(bits, f),
            {
                $( paste!([< lemma_unpacks_to_ $child >])(bits); )*
            }
        }
    };
    (
        root regions [ $( $rchild:ident )* ] { $( $_redge:tt )* }
        $( $name:ident regions [ $( $child:ident )* ] { $( $_edge:tt )* } )*
    ) => {
        unpacks_to_lemma_impl! {
            @node lemma_unpacks_to, spec_unpack, [ $( $rchild )* ]
        }
        $(
            paste! {
                unpacks_to_lemma_impl! {
                    @node [< lemma_unpacks_to_ $name >], [< spec_unpack_ $name >],
                        [ $( $child )* ]
                }
            }
        )*
    };
}

for_each_route_node!(unpacks_to_lemma_impl);
