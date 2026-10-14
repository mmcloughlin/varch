//! Unsigned integers refined by an inclusive upper bound.
use bidir::WellFormed;
use vstd::prelude::*;

/// Define an unsigned integer refined by an inclusive upper bound `MAX`,
/// backed by an unsigned integer and enforced by a type invariant.
macro_rules! define_umax {
    ($Ty:ident, $B:ident) => {
        verus! {

        /// An unsigned integer at most `MAX`.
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
            pub(crate) open spec fn inv(self) -> bool {
                self.wf()
            }

            /// The modulus of the type's values: their exclusive upper bound, `MAX + 1`.
            #[verifier::allow_in_spec]
            pub const fn modulus() -> u64
                returns
                    (MAX + 1) as u64,
            {
                MAX as u64 + 1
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
            pub const fn new(v: $B) -> Option<Self>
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

            pub broadcast group group_lemmas {
                $Ty::lemma_from_bits_of_view,
                $Ty::lemma_view_of_from_bits,
            }
        }

        } // verus!
    };
}

define_umax!(U8Max, u8);
define_umax!(U16Max, u16);
define_umax!(U32Max, u32);

verus! {

pub broadcast group group_umax_lemmas {
    U8Max::group_lemmas,
    U16Max::group_lemmas,
    U32Max::group_lemmas,
}

} // verus!
