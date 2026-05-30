//! Trait vocabulary for verified bidirectional mappings.
#![no_std]
#![forbid(unsafe_code)]

use vstd::prelude::*;

verus! {

/// A specification-level bidirectional mapping between a value of
/// `Self` and its encoded form `Self::Enc`.
pub trait SpecMapping: Sized {
    /// The encoded form.
    type Enc;

    spec fn spec_encode(self) -> Option<Self::Enc>;

    spec fn spec_decode(enc: Self::Enc) -> Option<Self>;
}

/// An executable bidirectional mapping, proved to agree with its
/// specification.
pub trait Mapping: SpecMapping {
    fn encode(&self) -> Option<Self::Enc>
        returns
            self.spec_encode(),
    ;

    fn decode(enc: Self::Enc) -> Option<Self>
        returns
            Self::spec_decode(enc),
    ;
}

/// The Enc-side round-trip law: encoding a decoded value recovers the
/// encoding it came from.
pub trait RoundTrip: SpecMapping {
    proof fn lemma_round_trip(enc: Self::Enc)
        ensures
            Self::spec_decode(enc) matches Some(v) ==> v.spec_encode() == Some(enc),
    ;
}

} // verus!
