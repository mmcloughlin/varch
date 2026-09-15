//! The values Arm's register diagram recommends.
use crate::generated::recommended::for_each_recommended;
use crate::generated::types;
#[cfg(verus_keep_ghost)]
use bidir::SpecMapping;
use vstd::prelude::*;

/// Implement the recommended-value predicate for each row of the
/// recommended table, and check it against the encoding's preferred set.
///
/// A row is an encoding's snake-case identifier, its field struct, its
/// mapping type and the lemma name to stamp, then a `(field, value)`
/// pair per should-be field.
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
                        == crate::encodings::$stem::$encdec::preferred_right(enc),
            {
            }
        )+

        } // verus!
    };
}

for_each_recommended!(recommended_impl);
