//! Refined operand-value primitives.
use vstd::prelude::*;

verus! {

/// An unsigned integer bounded above by `MAX` (inclusive). The type invariant
/// makes out-of-range values unrepresentable: no value can be constructed with
/// `v > MAX`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UMax<const MAX: u32> {
    v: u32,
}

impl<const MAX: u32> View for UMax<MAX> {
    type V = u32;

    closed spec fn view(&self) -> u32 {
        self.v
    }
}

impl<const MAX: u32> UMax<MAX> {
    #[verifier::type_invariant]
    spec fn inv(self) -> bool {
        self.v <= MAX
    }

    /// Specification twin of `new`.
    pub closed spec fn spec_new(v: u32) -> Option<Self> {
        if v <= MAX {
            Some(UMax { v })
        } else {
            None
        }
    }

    /// The bounded value at runtime; guaranteed `<= MAX`.
    pub fn value(&self) -> (r: u32)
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
    pub fn new(v: u32) -> (r: Option<Self>)
        ensures
            r == Self::spec_new(v),
    {
        if v <= MAX {
            Some(UMax { v })
        } else {
            None
        }
    }
}

// Adaptors to bidsl's fwd/back naming convention: encode gates on the bound, decode
// is the checked constructor.
pub open spec fn spec_encdec_umax_fwd<const MAX: u32>(x: UMax<MAX>) -> Option<u32> {
    if x@ <= MAX {
        Some(x@)
    } else {
        None
    }
}

pub open spec fn spec_encdec_umax_back<const MAX: u32>(b: u32) -> Option<UMax<MAX>> {
    UMax::<MAX>::spec_new(b)
}

pub fn encdec_umax_fwd<const MAX: u32>(x: UMax<MAX>) -> (r: Option<u32>)
    returns
        spec_encdec_umax_fwd(x),
{
    Some(x.value())
}

pub fn encdec_umax_back<const MAX: u32>(b: u32) -> (r: Option<UMax<MAX>>)
    returns
        spec_encdec_umax_back::<MAX>(b),
{
    UMax::new(b)
}

/// Round-trip law, broadcast so a consumer's round trip discharges by
/// `broadcast use umax_round_trip`.
pub broadcast proof fn umax_round_trip<const MAX: u32>(x: UMax<MAX>)
    ensures
        #[trigger] spec_encdec_umax_fwd(x) matches Some(b) ==> spec_encdec_umax_back::<MAX>(b)
            == Some(x),
{
    if spec_encdec_umax_fwd(x) matches Some(b) {
        assert(x == (UMax::<MAX> { v: x@ }));
    }
}

} // verus!
