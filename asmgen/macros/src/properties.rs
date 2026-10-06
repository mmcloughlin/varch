//! Static assertions that each mapping implements every bidir property.

/// Define the `properties` module from the instruction table.
#[doc(hidden)]
#[macro_export]
macro_rules! properties_module {
    () => {
        /// Static assertions that each mapping implements every bidir property.
        pub mod properties {
            use $crate::__private::{bidir::assert_bijection, paste::paste};

            crate::generated::table::for_each_inst!($crate::properties_impl);
        }
    };
}

/// Assert that each of an encoding's mappings is a bijection between its
/// ends, for each row of the instruction table.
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
            assert_bijection!(
                crate::generated::encodings::$stem::$encdec,
                crate::generated::types::$ir,
                crate::generated::types::$enc,
            );
            assert_bijection!(
                crate::packing::$packing,
                crate::generated::types::$enc,
                crate::encoding::Word,
            );
        )+

        assert_bijection!(crate::encoding::Embedding, crate::encoding::Inst, crate::encoding::Fields);
        assert_bijection!(crate::encoding::Packing, crate::encoding::Fields, crate::encoding::Word);
        assert_bijection!(crate::encoding::Encoding, crate::encoding::Inst, crate::encoding::Word);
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
