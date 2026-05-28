//! AArch64 assembler/disassembler.

#![no_std]
#![forbid(unsafe_code)]

mod generated;
mod imm;

pub use generated::{codec, encodings, operands, types};

use generated::table::for_each_inst;

/// A bidirectional mapping between a value of `Self` and its
/// encoded form `Self::Enc`.
pub trait Mapping: Sized {
    type Enc;
    fn encode(&self) -> Option<Self::Enc>;
    fn decode(enc: Self::Enc) -> Option<Self>;
}

macro_rules! impl_inst {
    ( $( $name:ident ($mask:literal, $value:literal) ; )+ ) => {
        /// An assembled AArch64 instruction in its IR form.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum Inst {
            $( $name(types::$name), )+
        }

        impl Mapping for Inst {
            type Enc = u32;

            fn encode(&self) -> Option<u32> {
                match self {
                    $( Self::$name(x) => x.encode(), )+
                }
            }

            fn decode(bits: u32) -> Option<Self> {
                $(
                    if (bits & $mask) == $value {
                        return Some(Self::$name(
                            <types::$name as Mapping>::decode(bits)?,
                        ));
                    }
                )+
                None
            }
        }
    };
}

for_each_inst!(impl_inst);
