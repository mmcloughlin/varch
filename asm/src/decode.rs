//! The decode tree: which encoding a word routes to.
use crate::generated::decode_tree::{for_each_route_leaf, for_each_route_node};
use paste::paste;
use vstd::prelude::*;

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
/// every sibling guard, and `spec_route` then folds down the path to
/// the leaf's `EncodingId`.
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
            pub(crate) closed spec fn $spec(bits: u32) -> Option<EncodingId> {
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

for_each_route_node!(route_node_impl);
for_each_route_leaf!(route_lemma_impl);
