//! Static assertions that each mapping implements every bidir property.

/// Define the `properties` module from the instruction table.
#[doc(hidden)]
#[macro_export]
macro_rules! properties_module {
    () => {
        /// Static assertions that each mapping implements every bidir property.
        pub mod properties {
            use $crate::__private::{
                bidir::ExecutableCanonicalBijection, paste::paste, vstd::prelude::*,
            };

            crate::generated::table::for_each_inst!($crate::properties_impl);
        }
    };
}

/// Enforce every property on both of an encoding's mappings, for each row of
/// the instruction table.
///
/// A row is an encoding's IR name and its snake-case identifier. The
/// implementation is the assertion: it compiles only where the mapping has
/// every one of the trait's supertraits. So are the mappings over the whole
/// instruction set.
#[doc(hidden)]
#[macro_export]
macro_rules! properties_impl {
    (
        @build
        $( $stem:ident $encdec:ident $packing:ident ; )+
    ) => {
        verus! {

        $(
            impl ExecutableCanonicalBijection for crate::generated::encodings::$stem::$encdec {

            }

            impl ExecutableCanonicalBijection for crate::packing::$packing {

            }
        )+

        impl ExecutableCanonicalBijection for crate::encoding::Embedding {

        }

        impl ExecutableCanonicalBijection for crate::encoding::Packing {

        }

        impl ExecutableCanonicalBijection for crate::encoding::Encoding {

        }

        } // verus!
    };
    ( $( $ir:ident $stem:ident ; )+ ) => {
        // Paste the mapping type names so the core of the macro can refer to
        // them as plain identifiers.
        paste! {
            $crate::properties_impl!(
                @build
                $( $stem [< Encdec $ir >] [< Packing $ir >] ; )+
            );
        }
    };
}
