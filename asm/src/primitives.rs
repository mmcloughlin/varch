//! Refined operand-value primitives.
use vstd::prelude::*;

verus! {

/// A `u8` bounded above by `MAX` (inclusive).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct U8Max<const MAX: u8> {
    v: u8,
}

impl<const MAX: u8> View for U8Max<MAX> {
    type V = u8;

    closed spec fn view(&self) -> u8 {
        self.v
    }
}

impl<const MAX: u8> U8Max<MAX> {
    #[verifier::type_invariant]
    spec fn inv(self) -> bool {
        self.v <= MAX
    }

    /// Specification twin of `new`.
    pub closed spec fn spec_new(v: u8) -> Option<Self> {
        if v <= MAX {
            Some(U8Max { v })
        } else {
            None
        }
    }

    /// The bounded value at runtime; guaranteed `<= MAX`.
    pub fn value(&self) -> (r: u8)
        ensures
            r == self@,
            r <= MAX,
    {
        proof {
            use_type_invariant(self);
        }
        self.v
    }

    /// Construct from a raw value, rejecting out-of-range inputs.
    pub fn new(v: u8) -> (r: Option<Self>)
        ensures
            r == Self::spec_new(v),
    {
        if v <= MAX {
            Some(U8Max { v })
        } else {
            None
        }
    }
}

// Adaptors to bidsl's fwd/back naming convention: encode gates on the bound, decode
// is the checked constructor.
pub open spec fn spec_encdec_u8max_fwd<const MAX: u8>(x: U8Max<MAX>) -> Option<u8> {
    if x@ <= MAX {
        Some(x@)
    } else {
        None
    }
}

pub open spec fn spec_encdec_u8max_back<const MAX: u8>(b: u8) -> Option<U8Max<MAX>> {
    U8Max::<MAX>::spec_new(b)
}

pub fn encdec_u8max_fwd<const MAX: u8>(x: U8Max<MAX>) -> (r: Option<u8>)
    returns
        spec_encdec_u8max_fwd(x),
{
    Some(x.value())
}

pub fn encdec_u8max_back<const MAX: u8>(b: u8) -> (r: Option<U8Max<MAX>>)
    returns
        spec_encdec_u8max_back::<MAX>(b),
{
    U8Max::new(b)
}

/// Round-trip law, encode side.
pub broadcast proof fn u8max_round_trip<const MAX: u8>(x: U8Max<MAX>)
    ensures
        #[trigger] spec_encdec_u8max_fwd(x) matches Some(b) ==> spec_encdec_u8max_back::<MAX>(b)
            == Some(x),
{
    if spec_encdec_u8max_fwd(x) matches Some(b) {
        assert(x == (U8Max::<MAX> { v: x@ }));
    }
}

/// Round-trip law, decode side.
pub broadcast proof fn u8max_round_trip_back<const MAX: u8>(b: u8)
    ensures
        #[trigger] spec_encdec_u8max_back::<MAX>(b) matches Some(x) ==> spec_encdec_u8max_fwd(x)
            == Some(b),
{
    if let Some(x) = spec_encdec_u8max_back::<MAX>(b) {
        assert(x == (U8Max::<MAX> { v: b }));
    }
}

} // verus!
