//! Representation of arbitrary-width bitvector in Verus specification language.
//!
//! This type corresponds to ASL's `bits(N)`. The operations provided mirror
//! those offered by ASL and support the specification of ASL semantics in
//! Verus.
use vstd::prelude::*;

verus! {

#[cfg(verus_keep_ghost)]
use vstd::arithmetic::power2::{lemma2_to64, lemma_pow2_pos, pow2};
#[cfg(verus_keep_ghost)]
use vstd::bits::{lemma_low_bits_mask_values, low_bits_mask};

/// A bitvector of `N` bits.
///
/// The underlying carrier is an unbounded natural number (Verus `nat`), so any
/// width can be represented.
#[expect(missing_debug_implementations, reason = "ghost types do not need Debug")]
pub ghost struct Bits<const N: u64> {
    pub x: nat,
}

impl<const N: u64> Bits<N> {
    /// Reports whether the value fits in the bit width.
    pub open spec fn wf(self) -> bool {
        self.x < pow2(N as nat)
    }

    /// The value holding the given bits.
    pub open spec fn new(x: nat) -> Bits<N>
        recommends
            x < pow2(N as nat),
    {
        Bits { x }
    }

    /// The all-zero value.
    pub open spec fn zeros() -> Bits<N> {
        Bits::<N>::new(0)
    }

    /// The all-zero value is well formed.
    pub proof fn lemma_zeros_wf()
        ensures
            Bits::<N>::zeros().wf(),
    {
        lemma_pow2_pos(N as nat);
    }

    /// The all-ones value.
    pub open spec fn ones() -> Bits<N> {
        Bits::<N>::new(low_bits_mask(N as nat))
    }

    /// The all-ones value is well formed.
    pub proof fn lemma_ones_wf()
        ensures
            Bits::<N>::ones().wf(),
    {
        lemma_pow2_pos(N as nat);
    }

    /// The value read as an unsigned integer (ASL's `UInt()`).
    pub open spec fn uint(self) -> nat {
        self.x
    }

    /// The value read as a signed integer (ASL's `SInt()`), taking the top bit
    /// as the sign.
    pub open spec fn sint(self) -> int
        recommends
            1 <= N,
            self.wf(),
    {
        if self.x >= pow2((N - 1) as nat) {
            self.x - pow2(N as nat)
        } else {
            self.x as int
        }
    }

    /// Reports whether every bit is zero (ASL's `IsZero()`).
    pub open spec fn is_zero(self) -> bool {
        self.x == 0
    }

    /// Reports whether every bit is one (ASL's `IsOnes()`).
    pub open spec fn is_ones(self) -> bool
        recommends
            self.wf(),
    {
        self.x == low_bits_mask(N as nat)
    }

    /// One where every bit is zero, and zero elsewhere (ASL's `IsZeroBit()`).
    ///
    /// This is [`Bits::is_zero`] as a one-bit value, which is the form a
    /// condition flag is written from.
    pub open spec fn is_zero_bit(self) -> Bits<1> {
        if self.is_zero() {
            Bits::<1>::ones()
        } else {
            Bits::<1>::zeros()
        }
    }

    /// A zero-test bit is well formed.
    pub proof fn lemma_is_zero_bit_wf(self)
        ensures
            self.is_zero_bit().wf(),
    {
        Bits::<1>::lemma_zeros_wf();
        Bits::<1>::lemma_ones_wf();
    }

    /// Every bit inverted (ASL's `NOT`).
    ///
    /// Inverting each of `N` bits leaves the difference from the all-ones
    /// value, so this is arithmetic and no width is out of its reach.
    pub open spec fn not(self) -> Bits<N>
        recommends
            self.wf(),
    {
        Bits::<N>::new((low_bits_mask(N as nat) - self.x) as nat)
    }

    /// Inverting a well-formed value is well formed.
    pub proof fn lemma_not_wf(self)
        requires
            self.wf(),
        ensures
            self.not().wf(),
    {
        lemma_pow2_pos(N as nat);
    }
}

/// The all-zero value reads back as zero.
proof fn test_zeros() {
    assert(Bits::<4>::zeros().uint() == 0);
}

/// The all-ones value reads back with every bit set.
proof fn test_ones() {
    lemma_low_bits_mask_values();
    assert(Bits::<4>::ones().uint() == 0b1111);
}

/// A signed reading takes the top bit as the sign.
proof fn test_sint() {
    lemma2_to64();
    assert(Bits::<4>::new(0b0011).sint() == 3);
    assert(Bits::<4>::new(0b1100).sint() == -4);
}

/// Only the all-zero value is zero.
proof fn test_is_zero() {
    assert(Bits::<4>::new(0b0000).is_zero());
    assert(!Bits::<4>::new(0b0001).is_zero());
}

/// Only the all-ones value is ones.
proof fn test_is_ones() {
    lemma_low_bits_mask_values();
    assert(Bits::<4>::new(0b1111).is_ones());
    assert(!Bits::<4>::new(0b1110).is_ones());
}

/// A zero test reads back as one bit either way.
proof fn test_is_zero_bit() {
    lemma_low_bits_mask_values();
    assert(Bits::<4>::new(0b0000).is_zero_bit().uint() == 1);
    assert(Bits::<4>::new(0b0001).is_zero_bit().uint() == 0);
}

/// Inversion turns every bit over.
proof fn test_not() {
    lemma_low_bits_mask_values();
    assert(Bits::<4>::new(0b1100).not().uint() == 0b0011);
}

} // verus!
