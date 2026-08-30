//! Trait vocabulary for verified bidirectional mappings.
#![no_std]
#![forbid(unsafe_code)]

pub mod mapping;

use vstd::prelude::*;

verus! {

/// Marks the canonical values of a type. Canonical values are the preferred
/// representatives of classes of values. By default, all values are canonical.
pub trait Canonical: Sized {
    open spec fn is_canonical(self) -> bool {
        true
    }
}

/// Marks the well-formed values of a type. By default, all values are
/// well-formed.
///
/// The well-formed property should typically coincide with the type's
/// invariant.  Implementations are recommended to specify a
/// `#[verifier::type_invariant]` that delegates to the `wf()` method.
pub trait WellFormed: Sized {
    open spec fn wf(self) -> bool {
        true
    }
}

/// A specification-level bidirectional mapping between a value of
/// `Self` and an encoded form `Enc`.
pub trait SpecMapping<Enc: Canonical>: Sized {
    spec fn spec_encode(self) -> Option<Enc>;

    spec fn spec_decode(enc: Enc) -> Option<Self>;
}

/// An executable bidirectional mapping, proved to agree with its
/// specification.
pub trait Mapping<Enc: Canonical>: SpecMapping<Enc> {
    fn encode(self) -> Option<Enc>
        returns
            self.spec_encode(),
    ;

    fn decode(enc: Enc) -> Option<Self>
        returns
            Self::spec_decode(enc),
    ;
}

/// Encoding round-trip law: decode after encode is the identity.
pub trait EncodeRoundTrip<Enc: Canonical>: SpecMapping<Enc> {
    /// Encoding a value then decoding the result returns the original,
    /// wherever encoding succeeds.
    proof fn round_trip(self)
        ensures
            self.spec_encode() matches Some(enc) ==> Self::spec_decode(enc) == Some(self),
    ;
}

/// Encode produces canonical encodings.
pub trait EncodeCanonical<Enc: Canonical>: SpecMapping<Enc> {
    /// Encode lands on a canonical encoding.
    proof fn encode_canonical(self)
        ensures
            self.spec_encode() matches Some(enc) ==> enc.is_canonical(),
    ;
}

/// Encode preserves well-formedness.
pub trait EncodeWellFormed<Enc: WellFormed + Canonical>: SpecMapping<Enc> + WellFormed {
    /// Encoding a well-formed value lands on a well-formed encoding.
    proof fn encode_wf(self)
        requires
            self.wf(),
        ensures
            self.spec_encode() matches Some(enc) ==> enc.wf(),
    ;
}

/// Decoding round-trip law on canonical encodings: encode after decode is the
/// identity.
pub trait DecodeRoundTrip<Enc: Canonical>: SpecMapping<Enc> {
    /// A canonical encoding is recovered by decoding it and encoding the
    /// result back.
    proof fn canonical_round_trip(enc: Enc)
        ensures
            enc.is_canonical() ==> (Self::spec_decode(enc) matches Some(v) ==> v.spec_encode()
                == Some(enc)),
    ;
}

/// A partial bijection onto the canonical encodings, the encoding side
/// conditioned on `is_canonical`.
pub trait ConditionalBijection<Enc: Canonical>: EncodeRoundTrip<Enc> + EncodeCanonical<
    Enc,
> + DecodeRoundTrip<Enc> {

}

impl<
    Enc: Canonical,
    T: EncodeRoundTrip<Enc> + EncodeCanonical<Enc> + DecodeRoundTrip<Enc>,
> ConditionalBijection<Enc> for T {

}

} // verus!
/// Implement `WellFormed` for a tuple, given its field indices and its
/// component type names in step.
macro_rules! declare_tuple_wf {
    ([$($n:tt)*], [$($A:ident)*]) => {
        verus! {

        /// A tuple is well-formed where every component is.
        impl<$($A: WellFormed),*> WellFormed for ($($A,)*) {
            open spec fn wf(self) -> bool {
                $(self.$n.wf())&&*
            }
        }

        } // verus!
    };
}

// Provide `WellFormed` implementations for tuples up to arity 12 (matching Rust
// and Verus standard library limits).
declare_tuple_wf!([0], [A0]);
declare_tuple_wf!([0 1], [A0 A1]);
declare_tuple_wf!([0 1 2], [A0 A1 A2]);
declare_tuple_wf!([0 1 2 3], [A0 A1 A2 A3]);
declare_tuple_wf!([0 1 2 3 4], [A0 A1 A2 A3 A4]);
declare_tuple_wf!([0 1 2 3 4 5], [A0 A1 A2 A3 A4 A5]);
declare_tuple_wf!([0 1 2 3 4 5 6], [A0 A1 A2 A3 A4 A5 A6]);
declare_tuple_wf!([0 1 2 3 4 5 6 7], [A0 A1 A2 A3 A4 A5 A6 A7]);
declare_tuple_wf!([0 1 2 3 4 5 6 7 8], [A0 A1 A2 A3 A4 A5 A6 A7 A8]);
declare_tuple_wf!([0 1 2 3 4 5 6 7 8 9], [A0 A1 A2 A3 A4 A5 A6 A7 A8 A9]);
declare_tuple_wf!([0 1 2 3 4 5 6 7 8 9 10], [A0 A1 A2 A3 A4 A5 A6 A7 A8 A9 A10]);
declare_tuple_wf!([0 1 2 3 4 5 6 7 8 9 10 11], [A0 A1 A2 A3 A4 A5 A6 A7 A8 A9 A10 A11]);

verus! {

#[cfg(verus_keep_ghost)]
mod spec_tests {
    use super::WellFormed;
    use vstd::prelude::*;

    /// A tuple is well-formed exactly where every component is.
    proof fn test_tuple_wf<T: WellFormed>(a: T, b: T, c: T) {
        assert((a,).wf() == a.wf());
        assert((a, b).wf() == (a.wf() && b.wf()));
        assert((a, b, c).wf() == (a.wf() && b.wf() && c.wf()));
    }

}

} // verus!
