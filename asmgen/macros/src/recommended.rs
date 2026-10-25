//! The field values the architecture recommends.

/// Define the `recommended` module from the recommended table.
#[doc(hidden)]
#[macro_export]
macro_rules! recommended_module {
    () => {
        /// The field values the architecture recommends.
        pub mod recommended {
            use crate::generated::types;
            #[cfg(verus_keep_ghost)]
            use $crate::__private::bidir::SpecMapping;
            use $crate::__private::prim::BaseType;
            use $crate::__private::vstd::prelude::*;

            crate::generated::recommended::for_each_recommended!($crate::recommended_impl);
        }
    };
}

/// Implement the recommended-value predicate for each row of the
/// recommended table, and check it against the encoding's preferred set.
///
/// A row is an encoding's snake-case identifier, its field struct, its
/// mapping type and the name of the lemma to define, then a
/// `(field, value)` pair per should-be field.
#[doc(hidden)]
#[macro_export]
macro_rules! recommended_impl {
    (
        $(
            $stem:ident $enc:ident $encdec:ident $lemma:ident {
                $( ( $field:ident, $value:literal ), )*
            }
        )+
    ) => {
        verus! {

        $(
            impl types::$enc {
                /// Reports whether every should-be field carries the
                /// value the architecture recommends.
                pub open spec fn spec_is_recommended(self) -> bool {
                    true $( && self.$field@ == $value )*
                }

                /// Reports whether every should-be field carries the
                /// value the architecture recommends.
                pub fn is_recommended(&self) -> bool
                    returns
                        self.spec_is_recommended(),
                {
                    true $( && self.$field.value() == $value )*
                }
            }

            /// The field sets the architecture recommends for this
            /// encoding are the ones its mapping prefers.
            pub proof fn $lemma(enc: types::$enc)
                ensures
                    enc.spec_is_recommended()
                        == crate::generated::encodings::$stem::$encdec::preferred_right(enc),
            {
            }
        )+

        } // verus!
    };
}
