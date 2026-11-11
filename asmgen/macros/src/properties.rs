//! Static assertions that each mapping is a bijection between its ends and is
//! total forward.

/// Define the `properties` module from the instruction table.
#[doc(hidden)]
#[macro_export]
macro_rules! properties_module {
    () => {
        /// Static assertions that each mapping is a bijection between its ends
        /// and is total forward.
        pub mod properties {
            use $crate::__private::{
                bidir::{assert_bijection, assert_total_forward},
                paste::paste,
            };

            crate::generated::table::for_each_inst!($crate::properties_impl);
        }
    };
}

/// Assert that each of an encoding's mappings is a bijection between its
/// ends and is total forward, for each row of the instruction table.
///
/// A row is an encoding's IR name and its snake-case identifier. The mappings
/// over the whole instruction set are asserted too.
#[doc(hidden)]
#[macro_export]
macro_rules! properties_impl {
    (
        @build
        $( $ir:ident $stem:ident $encdec:ident $packing:ident $enc:ident ; )+
    ) => {
        $(
            const _: () = assert_bijection::<
                crate::generated::encodings::$stem::$encdec,
                crate::generated::types::$ir,
                crate::generated::types::$enc,
            >();
            const _: () = assert_bijection::<
                crate::packing::$packing,
                crate::generated::types::$enc,
                crate::encoding::Word,
            >();
            const _: () = assert_total_forward::<crate::generated::encodings::$stem::$encdec>();
            const _: () = assert_total_forward::<crate::packing::$packing>();
        )+

        const _: () = assert_bijection::<
            crate::encoding::Embedding,
            crate::encoding::Inst,
            crate::encoding::Fields,
        >();
        const _: () = assert_bijection::<
            crate::encoding::Packing,
            crate::encoding::Fields,
            crate::encoding::Word,
        >();
        const _: () = assert_bijection::<
            crate::encoding::Encoding,
            crate::encoding::Inst,
            crate::encoding::Word,
        >();
        const _: () = assert_total_forward::<crate::encoding::Embedding>();
        const _: () = assert_total_forward::<crate::encoding::Packing>();
        const _: () = assert_total_forward::<crate::encoding::Encoding>();
    };
    ( $( $ir:ident $stem:ident ; )+ ) => {
        // Paste the mapping and encoding type names so the core of the macro
        // can refer to them as plain identifiers.
        paste! {
            $crate::properties_impl!(
                @build
                $( $ir $stem [< Encdec $ir >] [< Packing $ir >] [< Enc $ir >] ; )+
            );
        }
    };
}
