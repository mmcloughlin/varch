//! Primitive types with verified properties.
#![no_std]
#![forbid(unsafe_code)]

use bidir::WellFormed;
use vstd::prelude::*;

/// Define an unsigned integer refined by an inclusive upper bound `MAX`,
/// backed by an unsigned integer and enforced by a type invariant.
macro_rules! define_umax {
    ($Ty:ident, $B:ident) => {
        verus! {

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $Ty<const MAX: $B> {
            v: $B,
        }

        impl<const MAX: $B> View for $Ty<MAX> {
            type V = $B;

            closed spec fn view(&self) -> $B {
                self.v
            }
        }

        impl<const MAX: $B> WellFormed for $Ty<MAX> {
            open spec fn wf(self) -> bool {
                self@ <= MAX
            }
        }

        impl<const MAX: $B> $Ty<MAX> {
            /// Type invariant coincides with the well-formed property.
            #[verifier::type_invariant]
            closed spec fn inv(self) -> bool {
                self.wf()
            }

            /// Specification twin of `new`.
            pub open spec fn spec_new(v: $B) -> Option<Self> {
                if v <= MAX {
                    Some(Self::spec_from_bits(v))
                } else {
                    None
                }
            }

            /// Construct from a raw value, rejecting out-of-range inputs.
            pub fn new(v: $B) -> (r: Option<Self>)
                returns
                    Self::spec_new(v),
            {
                if v <= MAX {
                    Some($Ty { v })
                } else {
                    None
                }
            }

            /// The contained value.
            pub fn value(self) -> (r: $B)
                ensures
                    r == self@,
                    r <= MAX,
            {
                proof {
                    use_type_invariant(self);
                }
                self.v
            }

            /// The value holding the given bits.
            pub closed spec fn spec_from_bits(v: $B) -> Self {
                $Ty { v }
            }

            /// Rebuilding a value from its view recovers the value.
            pub broadcast proof fn lemma_from_bits_of_view(self)
                ensures
                    Self::spec_from_bits(#[trigger] self@) == self,
            {
            }

            /// Viewing a value built from bits recovers those bits.
            pub broadcast proof fn lemma_view_of_from_bits(v: $B)
                ensures
                    #[trigger] Self::spec_from_bits(v)@ == v,
            {
            }
        }

        } // verus!
    };
}

define_umax!(U8Max, u8);
define_umax!(U16Max, u16);

verus! {

pub broadcast group group_umax_lemmas {
    U8Max::lemma_from_bits_of_view,
    U8Max::lemma_view_of_from_bits,
    U16Max::lemma_from_bits_of_view,
    U16Max::lemma_view_of_from_bits,
}

} // verus!
/// Width aliases: `bN` is an `N`-bit value, bounded by the largest value `N`
/// bits hold, backed by the smallest unsigned integer that fits it.
#[expect(
    non_camel_case_types,
    reason = "the bN width aliases use a conventional lowercase name"
)]
mod widths {
    use super::{U8Max, U16Max};

    pub type b1 = U8Max<{ (1 << 1) - 1 }>;
    pub type b2 = U8Max<{ (1 << 2) - 1 }>;
    pub type b3 = U8Max<{ (1 << 3) - 1 }>;
    pub type b4 = U8Max<{ (1 << 4) - 1 }>;
    pub type b5 = U8Max<{ (1 << 5) - 1 }>;
    pub type b6 = U8Max<{ (1 << 6) - 1 }>;
    pub type b7 = U8Max<{ (1 << 7) - 1 }>;
    pub type b8 = U8Max<{ u8::MAX }>;
    pub type b9 = U16Max<{ (1 << 9) - 1 }>;
    pub type b10 = U16Max<{ (1 << 10) - 1 }>;
    pub type b11 = U16Max<{ (1 << 11) - 1 }>;
    pub type b12 = U16Max<{ (1 << 12) - 1 }>;
    pub type b13 = U16Max<{ (1 << 13) - 1 }>;
    pub type b14 = U16Max<{ (1 << 14) - 1 }>;
    pub type b15 = U16Max<{ (1 << 15) - 1 }>;
    pub type b16 = U16Max<{ u16::MAX }>;
}

pub use widths::*;
