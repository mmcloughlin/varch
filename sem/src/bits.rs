//! Representation of arbitrary-width bitvector in Verus specification language.
//!
//! This type corresponds to ASL's `bits(N)`. The operations provided mirror
//! those offered by ASL and support the specification of ASL semantics in
//! Verus.
use vstd::prelude::*;

verus! {

#[cfg(verus_keep_ghost)]
use vstd::arithmetic::power2::{lemma_pow2_pos, pow2};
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
    /// The value is well-formed: it fits in the bit width.
    pub open spec fn wf(self) -> bool {
        self.x < pow2(N as nat)
    }

    /// The value read as an unsigned integer (ASL's `UInt()`).
    pub open spec fn uint(self) -> nat {
        self.x
    }

    /// The all-zero value.
    pub open spec fn zeros() -> Bits<N> {
        Bits { x: 0 }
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
        Bits { x: low_bits_mask(N as nat) }
    }

    /// The all-ones value is well formed.
    pub proof fn lemma_ones_wf()
        ensures
            Bits::<N>::ones().wf(),
    {
        lemma_pow2_pos(N as nat);
    }
}

/// The all-zero value reads back as zero.
proof fn test_zeros()
    ensures
        Bits::<4>::zeros().uint() == 0,
{
}

/// The all-ones value reads back with every bit set.
proof fn test_ones()
    ensures
        Bits::<4>::ones().uint() == 0b1111,
{
    lemma_low_bits_mask_values();
}

} // verus!
