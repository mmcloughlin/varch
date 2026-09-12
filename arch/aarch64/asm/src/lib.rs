//! AArch64 assembler/disassembler.
#![no_std]
#![forbid(unsafe_code)]

mod decode;
mod generated;
mod imm;
pub mod packing;
mod regs;
#[cfg(verus_keep_ghost)]
mod spec_tests;

pub use bidir::{
    LandsLeft, LandsRight, Mapping, RoundTripLeft, RoundTripRight, SpecMapping, WellFormed,
};
pub use builtins::{U8Max, U16Max};
pub use generated::{builtins, encodings, operands, types};
pub use sem::semantics::Semantics;

use generated::table::for_each_inst;
use paste::paste;
use vstd::prelude::*;

verus! {

/// An instruction word.
#[derive(Debug)]
pub struct Word(pub u32);

impl WellFormed for Word {

}

} // verus!
/// Build the `Fields` sum over the encodings.
macro_rules! impl_fields {
    ( $( $ir:ident $_stem:ident ; )+ ) => {
        verus! {
            /// The bit fields of any supported instruction, tagged by encoding.
            ///
            /// A decoding stage between the raw word and the IR: the decode
            /// tree reads a word into the matching variant, and the `Inst`
            /// layer lifts a variant to and from its IR.
            #[derive(Debug)]
            pub enum Fields {
                $( $ir(paste!(types::[< Enc $ir >])), )+
            }
        }
    };
}

macro_rules! impl_inst {
    ( @build $( $name:ident $packing:ident $encdec:ident $stem:ident ; )+ ) => {
        verus! {
            /// An assembled AArch64 instruction in its IR form.
            #[verifier::allow(autoderive_clone_without_spec)]
            #[derive(Debug, Clone, PartialEq, Eq)]
            pub enum Inst {
                $( $name(types::$name), )+
            }

            impl Inst {
                pub open spec fn spec_encode(self) -> Option<u32> {
                    match self {
                        $(
                            Self::$name(x) => {
                                match crate::encodings::$stem::$encdec::spec_forward(x) {
                                    Some(e) => match crate::packing::$packing::spec_forward(e) {
                                        Some(w) => Some(w.0),
                                        None => None,
                                    },
                                    None => None,
                                }
                            },
                        )+
                    }
                }

                /// Encode this instruction to its 32-bit word.
                pub fn encode(self) -> Option<u32>
                    returns
                        self.spec_encode(),
                {
                    match self {
                        $(
                            Self::$name(x) => {
                                let e = crate::encodings::$stem::$encdec::forward(x)?;
                                Some(crate::packing::$packing::forward(e)?.0)
                            },
                        )+
                    }
                }

                /// Decode a 32-bit word into an instruction.
                pub fn decode(bits: u32) -> Option<Self> {
                    match crate::decode::unpack(bits)? {
                        $(
                            Fields::$name(e) => Some(Self::$name(crate::encodings::$stem::$encdec::back(e)?)),
                        )+
                    }
                }
            }
        }
    };
    ( $( $name:ident $stem:ident ; )+ ) => {
        // Paste the encoding and mapping type names so the core of the macro
        // can refer to them as plain identifiers.
        paste! {
            impl_inst!(
                @build
                $( $name [< Packing $name >] [< Encdec $name >] $stem ; )+
            );
        }
    };
}

for_each_inst!(impl_fields);
for_each_inst!(impl_inst);
