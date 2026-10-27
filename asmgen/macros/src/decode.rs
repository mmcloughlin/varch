//! The decode tree: the encoding fields a word unpacks to.

/// Define the `decode` module from the decode tree and the instruction table.
#[doc(hidden)]
#[macro_export]
macro_rules! decode_module {
    () => {
        /// The decode tree: the encoding fields a word unpacks to.
        mod decode {
            use crate::{Fields, Uint, Word};
            #[cfg(verus_keep_ghost)]
            use $crate::__private::bidir::SpecMapping;
            use $crate::__private::{bidir::Mapping, paste::paste, vstd::prelude::*};

            crate::generated::decode_tree::for_each_route_node!($crate::route_node_impl);
            crate::generated::decode_tree::for_each_route_leaf!($crate::route_lemma_impl);
            crate::generated::table::for_each_inst!($crate::unpacks_to_impl);
            crate::generated::decode_tree::for_each_route_node!($crate::unpacks_to_lemma_impl);
        }
    };
}

/// Implement the per-leaf decode-tree `unpack` lemmas from the leaf table.
///
/// A row is the encoding's IR name, the name of the lemma to define, its
/// fixed `(mask, value)`, its guards, and one step per node on its routing
/// path: the taken edge's guard terms and the term lists of the edges tried
/// before it, a term `(field, lsb, mask, value)` pinning one discriminator
/// field. A guard is a term testing a field for a value its type excludes.
/// The lemma name is supplied whole because a proof function name cannot be
/// pasted from parts inside `verus!`.
///
/// The lemma proves any word the encoding accepts that fails its guards
/// unpacks as that encoding does: one bit-vector assert establishes each
/// taken guard and refutes the guards tried before it, and `spec_unpack`
/// then folds down the path to the leaf.
#[doc(hidden)]
#[macro_export]
macro_rules! route_lemma_impl {
    (
        @build
        $(
            $ir:ident $packing:ident $lemma:ident ( $mask:literal, $value:literal )
            guards [ $( ( $gf:ident, $gl:literal, $gm:literal, $gv:literal ) ),* ] {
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
                pub(crate) proof fn $lemma(bits: Uint)
                    ensures
                        (bits & $mask) == $value $( && ((bits >> $gl) & $gm) != $gv )*
                            ==> spec_unpack(bits)
                            == match crate::packing::$packing::spec_back(Word(bits)) {
                                Some(e) => Some(Fields::$ir(e)),
                                None => None,
                            },
                {
                    if (bits & $mask) == $value $( && ((bits >> $gl) & $gm) != $gv )* {
                        assert(
                            $(
                                $( ((bits >> $tl) & $tm) == $tv )&&+
                                $( && !( $( ((bits >> $sl) & $sm) == $sv )&&+ ) )*
                            )&&+
                        ) by (bit_vector)
                            requires
                                (bits & $mask) == $value,
                                $( ((bits >> $gl) & $gm) != $gv, )*
                        ;
                    }
                }
            )+
        }
    };
    (
        $(
            $ir:ident $lemma:ident ( $mask:literal, $value:literal ) guards $guards:tt { $( $steps:tt )+ }
        )+
    ) => {
        // Paste the mapping type name so the core of the macro can refer to it
        // as a plain identifier.
        paste! {
            $crate::route_lemma_impl!(
                @build
                $( $ir [< Packing $ir >] $lemma ( $mask, $value ) guards $guards { $( $steps )+ } )+
            );
        }
    };
}

/// The expression a route edge dispatches to: the child node's unpacking
/// applied to the word, or the leaf encoding's packing mapping read
/// backwards and lifted into the fields sum.
///
/// A node's unpacking is named `<prefix><name>`, the prefix selecting the
/// spec function or the exec one. A leaf reaches the same one through the
/// mapping's own pair of methods, which do not share a stem, so the method
/// name is threaded in beside the prefix.
#[doc(hidden)]
#[macro_export]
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
/// Each row defines a spec unpacking and an exec unpacking proved to return
/// it, both the same if-chain over the edge guards with `None` when no guard
/// matches.
///
/// The reserved `root` row defines the `unpack` and `spec_unpack` entry
/// points; every other row pastes its name into `unpack_<name>` and
/// `spec_unpack_<name>`, which is also how region edges resolve their
/// child calls.
#[doc(hidden)]
#[macro_export]
macro_rules! route_node_impl {
    (
        @node $exec:ident, $spec:ident {
            $( [ $( ( $f:ident, $lsb:literal, $m:literal, $v:literal ) ),+ ] => $child:tt ; )+
        }
    ) => {
        verus! {
            pub(crate) closed spec fn $spec(bits: Uint) -> Option<Fields> {
                $(
                    if $( ((bits >> $lsb) & $m) == $v )&&+ {
                        $crate::route_child!(spec_unpack_, spec_back, bits, $child)
                    } else
                )+
                { None }
            }

            pub(crate) fn $exec(bits: Uint) -> Option<Fields>
                returns
                    $spec(bits),
            {
                $(
                    if $( ((bits >> $lsb) & $m) == $v )&&+ {
                        $crate::route_child!(unpack_, back, bits, $child)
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
        $crate::route_node_impl! { @node unpack, spec_unpack { $( $redge )* } }
        $(
            paste! {
                $crate::route_node_impl! {
                    @node [< unpack_ $name >], [< spec_unpack_ $name >] { $( $edge )* }
                }
            }
        )*
    };
}

/// Build `unpacks_to` over the fields sum.
#[doc(hidden)]
#[macro_export]
macro_rules! unpacks_to_impl {
    ( @build $( $ir:ident $packing:ident ; )+ ) => {
        verus! {
            /// Reports whether `bits` unpacks to `f` at the packing mapping
            /// of `f`'s own encoding.
            pub(crate) open spec fn unpacks_to(bits: Uint, f: Fields) -> bool {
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
            $crate::unpacks_to_impl!( @build $( $ir [< Packing $ir >] ; )+ );
        }
    };
}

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
#[doc(hidden)]
#[macro_export]
macro_rules! unpacks_to_lemma_impl {
    ( @node $lemma:ident, $spec:ident, [ $( $child:ident )* ] ) => {
        verus! {
            pub(crate) proof fn $lemma(bits: Uint)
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
        $crate::unpacks_to_lemma_impl! {
            @node lemma_unpacks_to, spec_unpack, [ $( $rchild )* ]
        }
        $(
            paste! {
                $crate::unpacks_to_lemma_impl! {
                    @node [< lemma_unpacks_to_ $name >], [< spec_unpack_ $name >],
                        [ $( $child )* ]
                }
            }
        )*
    };
}
