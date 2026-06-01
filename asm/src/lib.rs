//! AArch64 assembler/disassembler.
#![no_std]
#![forbid(unsafe_code)]

mod generated;
mod imm;

pub use bidir::{Canonical, Mapping, RoundTrip, SpecMapping};
pub use generated::{encodings, operands, types};

use generated::table::for_each_inst;
use paste::paste;
use vstd::prelude::*;

verus! {

/// An instruction word.
pub struct Word(pub u32);

impl Canonical for Word {

}

} // verus!
/// Implement the mapping traits for each encoding in terms of the
/// bidsl-generated mappings.
macro_rules! impl_codec {
    ( $( $ir:ident $stem:ident ; )+ ) => {
        verus! {
            $(
                impl SpecMapping for types::$ir {
                    type Enc = paste!(crate::types::[< Enc $ir >]);

                    open spec fn spec_encode(self) -> Option<Self::Enc> {
                        paste!(crate::encodings::$stem::[< spec_encdec_ $stem _fwd >])(self)
                    }

                    open spec fn spec_decode(enc: Self::Enc) -> Option<Self> {
                        paste!(crate::encodings::$stem::[< spec_encdec_ $stem _back >])(enc)
                    }
                }

                impl Mapping for types::$ir {
                    fn encode(self) -> Option<Self::Enc> {
                        paste!(crate::encodings::$stem::[< encdec_ $stem _fwd >])(self)
                    }

                    fn decode(enc: Self::Enc) -> Option<Self> {
                        paste!(crate::encodings::$stem::[< encdec_ $stem _back >])(enc)
                    }
                }

                impl Canonical for paste!(crate::types::[< Enc $ir >]) {
                }

                impl RoundTrip for types::$ir {
                    proof fn round_trip(self) {
                    }

                    proof fn encode_canonical(self) {
                    }

                    proof fn canonical_round_trip(enc: Self::Enc) {
                    }
                }
            )+
        }
    };
}

/// Build the `Fields` sum over the encodings and dispatch `pack`/`unpack`
/// to the matching encoding struct.
macro_rules! impl_fields {
    ( $( $ir:ident $stem:ident ; )+ ) => {
        pub(crate) enum Fields {
            $( $ir(<types::$ir as SpecMapping>::Enc), )+
        }

        impl Fields {
            pub(crate) fn unpack(bits: u32) -> Option<Self> {
                $(
                    if let Some(e) = <<types::$ir as SpecMapping>::Enc>::unpack(bits) {
                        return Some(Self::$ir(e));
                    }
                )+
                None
            }

            pub(crate) fn pack(&self) -> u32 {
                match self {
                    $( Self::$ir(e) => e.pack(), )+
                }
            }
        }
    };
}

macro_rules! impl_inst {
    ( $( $name:ident $stem:ident ; )+ ) => {
        /// An assembled AArch64 instruction in its IR form.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum Inst {
            $( $name(types::$name), )+
        }

        impl Inst {
            /// Encode this instruction to its 32-bit word.
            pub fn encode(self) -> Option<u32> {
                match self {
                    $(
                        Self::$name(x) => Some(
                            Fields::$name(<types::$name as Mapping>::encode(x)?).pack(),
                        ),
                    )+
                }
            }

            /// Decode a 32-bit word into an instruction.
            pub fn decode(bits: u32) -> Option<Self> {
                match Fields::unpack(bits)? {
                    $(
                        Fields::$name(e) => Some(Self::$name(
                            <types::$name as Mapping>::decode(e)?,
                        )),
                    )+
                }
            }
        }
    };
}

for_each_inst!(impl_fields);
for_each_inst!(impl_codec);
for_each_inst!(impl_inst);
