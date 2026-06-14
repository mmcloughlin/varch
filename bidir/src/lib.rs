//! Trait vocabulary for verified bidirectional mappings.
#![no_std]
#![forbid(unsafe_code)]

use vstd::prelude::*;

verus! {

/// Marks the canonical values of a type. Canonical values are the preferred
/// representatives of classes of values. By default, all values are canonical.
pub trait Canonical: Sized {
    open spec fn is_canonical(self) -> bool {
        true
    }
}

/// A specification-level bidirectional mapping between a value of
/// `Self` and its encoded form `Self::Enc`.
pub trait SpecMapping: Sized {
    /// The encoded form.
    type Enc: Canonical;

    spec fn spec_encode(self) -> Option<Self::Enc>;

    spec fn spec_decode(enc: Self::Enc) -> Option<Self>;
}

/// An executable bidirectional mapping, proved to agree with its
/// specification.
pub trait Mapping: SpecMapping {
    fn encode(self) -> Option<Self::Enc>
        returns
            self.spec_encode(),
    ;

    fn decode(enc: Self::Enc) -> Option<Self>
        returns
            Self::spec_decode(enc),
    ;
}

/// Encoding round-trip law: decode after encode is the identity.
pub trait EncodeRoundTrip: SpecMapping {
    /// Encoding a value then decoding the result returns the original,
    /// wherever encoding succeeds.
    proof fn round_trip(self)
        ensures
            self.spec_encode() matches Some(enc) ==> Self::spec_decode(enc) == Some(self),
    ;
}

/// Encode produces canonical encodings.
pub trait EncodeCanonical: SpecMapping {
    /// Encode lands on a canonical encoding.
    proof fn encode_canonical(self)
        ensures
            self.spec_encode() matches Some(enc) ==> enc.is_canonical(),
    ;
}

/// Decoding round-trip law on canonical encodings: encode after decode is the
/// identity.
pub trait DecodeRoundTrip: SpecMapping {
    /// A canonical encoding is recovered by decoding it and encoding the
    /// result back.
    proof fn canonical_round_trip(enc: Self::Enc)
        ensures
            enc.is_canonical() ==> (Self::spec_decode(enc) matches Some(v) ==> v.spec_encode()
                == Some(enc)),
    ;
}

/// A partial bijection onto the canonical encodings, the encoding side
/// conditioned on `is_canonical`.
pub trait ConditionalBijection: EncodeRoundTrip + EncodeCanonical + DecodeRoundTrip {

}

impl<T: EncodeRoundTrip + EncodeCanonical + DecodeRoundTrip> ConditionalBijection for T {

}

} // verus!
