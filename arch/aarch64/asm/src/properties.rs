//! Static assertions that each mapping implements every bidir property.
use crate::generated::table::for_each_inst;
use bidir::{CanonicalBijection, LandsLeft, LandsRight, Mapping, RoundTripLeft, RoundTripRight};
use paste::paste;
use vstd::prelude::*;

verus! {

/// A mapping with an executable implementation that is a bijection on its
/// canonical values.
pub trait ExecutableCanonicalBijection:
    Mapping + RoundTripLeft + RoundTripRight + LandsLeft + LandsRight + CanonicalBijection {

}

} // verus!
/// Enforce every property on both of an encoding's mappings, for each row of
/// the instruction table.
///
/// A row is an encoding's IR name and its snake-case identifier. The
/// implementation is the assertion: it compiles only where the mapping has
/// every one of the trait's supertraits.
macro_rules! properties_impl {
    (
        @build
        $( $stem:ident $encdec:ident $packing:ident ; )+
    ) => {
        verus! {

        $(
            impl ExecutableCanonicalBijection for crate::encodings::$stem::$encdec {

            }

            impl ExecutableCanonicalBijection for crate::packing::$packing {

            }
        )+

        } // verus!
    };
    ( $( $ir:ident $stem:ident ; )+ ) => {
        // Paste the mapping type names so the core of the macro can refer to
        // them as plain identifiers.
        paste! {
            properties_impl!(
                @build
                $( $stem [< Encdec $ir >] [< Packing $ir >] ; )+
            );
        }
    };
}

for_each_inst!(properties_impl);

verus! {

impl ExecutableCanonicalBijection for crate::encoding::Embedding {

}

impl ExecutableCanonicalBijection for crate::encoding::Packing {

}

impl ExecutableCanonicalBijection for crate::encoding::Encoding {

}

} // verus!
