//! Arbitrary-width bitvectors, corresponding to ASL's `bits(N)`.
//!
//! The operations mirror ASL's own, so an encoding's derived semantics can be
//! written in terms of them.
use vstd::prelude::*;

verus! {

#[cfg(verus_keep_ghost)]
use vstd::arithmetic::div_mod::lemma_small_mod;
#[cfg(verus_keep_ghost)]
use vstd::arithmetic::mul::{lemma_mul_inequality, lemma_mul_is_distributive_add_other_way};
#[cfg(verus_keep_ghost)]
use vstd::arithmetic::power2::{
    lemma2_to64,
    lemma_pow2_adds,
    lemma_pow2_pos,
    lemma_pow2_strictly_increases,
    pow2,
};
#[cfg(verus_keep_ghost)]
use vstd::bits::{lemma_low_bits_mask_values, lemma_u64_low_bits_mask_is_mod, low_bits_mask};

/// A bitvector of `N` bits.
///
/// The underlying carrier is an unbounded natural number (Verus `nat`), so any
/// width can be represented.
#[expect(missing_debug_implementations, reason = "ghost types do not need Debug")]
pub ghost struct Bits<const N: u64> {
    pub x: nat,
}

impl<const N: u64> Bits<N> {
    /// Reports whether the value fits the width.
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

    /// The all-zero value (ASL's `Zeros`).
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

    /// The all-ones value (ASL's `Ones`).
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

    /// The `N`-bit slice of an integer at offset `OFF` (ASL's `v[OFF +: N]`).
    ///
    /// A negative value is represented in two's complement.
    pub open spec fn int_slice<const OFF: u64>(v: int) -> Bits<N> {
        // Verus spec division is Euclidean with a non-negative remainder. At a
        // positive divisor here, this agrees with ASL's `DIVRM` and `MOD`, so a
        // negative value needs no sign case.
        Bits::<N>::new(((v / pow2(OFF as nat) as int) % pow2(N as nat) as int) as nat)
    }

    /// A slice of an integer is well formed.
    pub proof fn lemma_int_slice_wf<const OFF: u64>(v: int)
        ensures
            Bits::<N>::int_slice::<OFF>(v).wf(),
    {
        lemma_pow2_pos(N as nat);
    }

    /// The low `N` bits of an integer.
    pub open spec fn trunc(v: int) -> Bits<N> {
        Bits::<N>::int_slice::<0>(v)
    }

    /// A truncated integer is well formed.
    pub proof fn lemma_trunc_wf(v: int)
        ensures
            Bits::<N>::trunc(v).wf(),
    {
        Bits::<N>::lemma_int_slice_wf::<0>(v);
    }

    /// The concatenation of the bits `hi` above the bits `lo` (ASL's `hi :: lo`).
    ///
    /// The caller must ensure the widths agree (`H + L == N`), since stable Rust
    /// has no arithmetic on const generic parameters.
    pub open spec fn concat<const H: u64, const L: u64>(hi: Bits<H>, lo: Bits<L>) -> Bits<N>
        recommends
            H + L == N,
            hi.wf(),
            lo.wf(),
    {
        Bits::<N>::new(hi.x * pow2(L as nat) + lo.x)
    }

    /// Concatenating well-formed values is well formed.
    pub proof fn lemma_concat_wf<const H: u64, const L: u64>(hi: Bits<H>, lo: Bits<L>)
        requires
            H + L == N,
            hi.wf(),
            lo.wf(),
        ensures
            Bits::<N>::concat::<H, L>(hi, lo).wf(),
    {
        lemma_pow2_adds(H as nat, L as nat);
        lemma_mul_inequality(hi.x as int + 1, pow2(H as nat) as int, pow2(L as nat) as int);
        lemma_mul_is_distributive_add_other_way(pow2(L as nat) as int, hi.x as int, 1);
    }

    /// The value read as an unsigned integer (ASL's `UInt`).
    pub open spec fn uint(self) -> nat {
        self.x
    }

    /// The value read as a signed integer (ASL's `SInt`), taking the top bit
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

    /// Reports whether every bit is zero (ASL's `IsZero`).
    pub open spec fn is_zero(self) -> bool {
        self.x == 0
    }

    /// Reports whether every bit is one (ASL's `IsOnes`).
    pub open spec fn is_ones(self) -> bool
        recommends
            self.wf(),
    {
        self.x == low_bits_mask(N as nat)
    }

    /// One if every bit is zero, zero if not (ASL's `IsZeroBit`).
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

    /// Bitwise not (ASL's `NOT`). Computes `!self` within the width.
    pub open spec fn not(self) -> Bits<N>
        recommends
            self.wf(),
    {
        Bits::<N>::new((low_bits_mask(N as nat) - self.x) as nat)
    }

    /// Bitwise not is well formed.
    pub proof fn lemma_not_wf(self)
        requires
            self.wf(),
        ensures
            self.not().wf(),
    {
        lemma_pow2_pos(N as nat);
    }

    /// Bitwise and (ASL's `AND`). Computes `self & b`.
    ///
    /// Faithful only up to 64 bits, the width of the native operation this
    /// casts to.
    pub open spec fn and(self, b: Bits<N>) -> Bits<N>
        recommends
            N <= 64,
            self.wf(),
            b.wf(),
    {
        Bits::<N>::new(((self.x as u64) & (b.x as u64)) as nat)
    }

    /// Bitwise and is well formed.
    pub proof fn lemma_and_wf(self, b: Bits<N>)
        requires
            N <= 64,
            self.wf(),
            b.wf(),
        ensures
            self.and(b).wf(),
    {
        lemma2_to64();
        if N < 64 {
            let x = self.x as u64;
            let y = b.x as u64;
            let m = low_bits_mask(N as nat) as u64;
            lemma_mask_is_identity(self.x, N);
            lemma_mask_is_identity(b.x, N);
            lemma_u64_low_bits_mask_is_mod(x & y, N as nat);
            assert(((x & y) & m) == ((x & m) & (y & m))) by (bit_vector);
        }
    }

    /// Bitwise or (ASL's `OR`). Computes `self | b`.
    ///
    /// Faithful only up to 64 bits, the width of the native operation this
    /// casts to.
    pub open spec fn or(self, b: Bits<N>) -> Bits<N>
        recommends
            N <= 64,
            self.wf(),
            b.wf(),
    {
        Bits::<N>::new(((self.x as u64) | (b.x as u64)) as nat)
    }

    /// Bitwise or is well formed.
    pub proof fn lemma_or_wf(self, b: Bits<N>)
        requires
            N <= 64,
            self.wf(),
            b.wf(),
        ensures
            self.or(b).wf(),
    {
        lemma2_to64();
        if N < 64 {
            let x = self.x as u64;
            let y = b.x as u64;
            let m = low_bits_mask(N as nat) as u64;
            lemma_mask_is_identity(self.x, N);
            lemma_mask_is_identity(b.x, N);
            lemma_u64_low_bits_mask_is_mod(x | y, N as nat);
            assert(((x | y) & m) == ((x & m) | (y & m))) by (bit_vector);
        }
    }

    /// Bitwise exclusive or (ASL's `XOR`). Computes `self ^ b`.
    ///
    /// Faithful only up to 64 bits, the width of the native operation this
    /// casts to.
    pub open spec fn xor(self, b: Bits<N>) -> Bits<N>
        recommends
            N <= 64,
            self.wf(),
            b.wf(),
    {
        Bits::<N>::new(((self.x as u64) ^ (b.x as u64)) as nat)
    }

    /// Bitwise exclusive or is well formed.
    pub proof fn lemma_xor_wf(self, b: Bits<N>)
        requires
            N <= 64,
            self.wf(),
            b.wf(),
        ensures
            self.xor(b).wf(),
    {
        lemma2_to64();
        if N < 64 {
            let x = self.x as u64;
            let y = b.x as u64;
            let m = low_bits_mask(N as nat) as u64;
            lemma_mask_is_identity(self.x, N);
            lemma_mask_is_identity(b.x, N);
            lemma_u64_low_bits_mask_is_mod(x ^ y, N as nat);
            assert(((x ^ y) & m) == ((x & m) ^ (y & m))) by (bit_vector);
        }
    }

    /// The `W` bits at offset `OFF` (ASL's `v[OFF +: W]`).
    pub open spec fn slice<const OFF: u64, const W: u64>(self) -> Bits<W>
        recommends
            OFF + W <= N,
    {
        Bits::<W>::int_slice::<OFF>(self.x as int)
    }

    /// A slice is well formed.
    pub proof fn lemma_slice_wf<const OFF: u64, const W: u64>(self)
        ensures
            self.slice::<OFF, W>().wf(),
    {
        Bits::<W>::lemma_int_slice_wf::<OFF>(self.x as int);
    }

    /// The bit at index `i` (ASL's `v[i]`).
    ///
    /// The index is a value rather than a const generic argument, so it can be
    /// relative to the width, such as the top bit. [`Bits::slice`] takes a
    /// constant offset instead.
    pub open spec fn bit(self, i: u64) -> Bits<1>
        recommends
            i < N,
    {
        Bits::<1>::new((self.x / pow2(i as nat)) % 2)
    }

    /// A single bit is well formed.
    pub proof fn lemma_bit_wf(self, i: u64)
        ensures
            self.bit(i).wf(),
    {
        lemma2_to64();
    }

    /// Wrapping addition (ASL's `+`). Computes `self + b`, wrapping around at
    /// the boundary of the type.
    pub open spec fn add(self, b: Bits<N>) -> Bits<N> {
        Bits::<N>::trunc(self.x as int + b.x as int)
    }

    /// Wrapping addition is well formed.
    pub proof fn lemma_add_wf(self, b: Bits<N>)
        ensures
            self.add(b).wf(),
    {
        Bits::<N>::lemma_trunc_wf(self.x as int + b.x as int);
    }

    /// Wrapping subtraction (ASL's `-`). Computes `self - b`, wrapping around
    /// at the boundary of the type.
    pub open spec fn sub(self, b: Bits<N>) -> Bits<N> {
        Bits::<N>::trunc(self.x as int - b.x as int)
    }

    /// Wrapping subtraction is well formed.
    pub proof fn lemma_sub_wf(self, b: Bits<N>)
        ensures
            self.sub(b).wf(),
    {
        Bits::<N>::lemma_trunc_wf(self.x as int - b.x as int);
    }

    /// Wrapping addition of an integer (ASL's `+`). Computes `self + v`,
    /// wrapping around at the boundary of the type.
    pub open spec fn add_int(self, v: int) -> Bits<N> {
        Bits::<N>::trunc(self.x as int + v)
    }

    /// Wrapping addition of an integer is well formed.
    pub proof fn lemma_add_int_wf(self, v: int)
        ensures
            self.add_int(v).wf(),
    {
        Bits::<N>::lemma_trunc_wf(self.x as int + v);
    }

    /// Wrapping subtraction of an integer (ASL's `-`). Computes `self - v`,
    /// wrapping around at the boundary of the type.
    pub open spec fn sub_int(self, v: int) -> Bits<N> {
        Bits::<N>::trunc(self.x as int - v)
    }

    /// Wrapping subtraction of an integer is well formed.
    pub proof fn lemma_sub_int_wf(self, v: int)
        ensures
            self.sub_int(v).wf(),
    {
        Bits::<N>::lemma_trunc_wf(self.x as int - v);
    }
}

/// Masking a value that fits the width leaves it unchanged.
proof fn lemma_mask_is_identity(x: nat, n: u64)
    requires
        n < 64,
        x < pow2(n as nat),
    ensures
        ((x as u64) & (low_bits_mask(n as nat) as u64)) == (x as u64),
{
    lemma2_to64();
    lemma_pow2_strictly_increases(n as nat, 64);
    lemma_u64_low_bits_mask_is_mod(x as u64, n as nat);
    lemma_small_mod(x, pow2(n as nat));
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

/// A slice of an integer reads the bits at the offset, negative or not.
proof fn test_int_slice() {
    lemma2_to64();
    assert(Bits::<4>::int_slice::<8>(0x0ab0).uint() == 0xa);
    assert(Bits::<4>::int_slice::<0>(-1).uint() == 0b1111);
    assert(Bits::<4>::int_slice::<4>(-3).uint() == 0b1111);
}

/// Truncation keeps the low bits.
proof fn test_trunc() {
    lemma2_to64();
    assert(Bits::<4>::trunc(0x1c).uint() == 0xc);
    assert(Bits::<4>::trunc(-2).uint() == 0b1110);
}

/// Concatenation puts the first operand above the second.
proof fn test_concat() {
    lemma2_to64();
    assert(Bits::<8>::concat(Bits::<4>::new(0b1010), Bits::<4>::new(0b0011)).uint() == 0b1010_0011);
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

/// Bitwise and keeps the bits both operands have.
proof fn test_and() {
    assert((0b1100u64 & 0b1010u64) == 0b1000u64) by (compute_only);
    assert(Bits::<4>::new(0b1100).and(Bits::<4>::new(0b1010)).uint() == 0b1000);
}

/// Bitwise or keeps the bits either operand has.
proof fn test_or() {
    assert((0b1100u64 | 0b1010u64) == 0b1110u64) by (compute_only);
    assert(Bits::<4>::new(0b1100).or(Bits::<4>::new(0b1010)).uint() == 0b1110);
}

/// Bitwise exclusive or keeps the bits exactly one operand has.
proof fn test_xor() {
    assert((0b1100u64 ^ 0b1010u64) == 0b0110u64) by (compute_only);
    assert(Bits::<4>::new(0b1100).xor(Bits::<4>::new(0b1010)).uint() == 0b0110);
}

/// Bitwise and keeps the bits both operands have at 64 bits.
proof fn test_and_at_64() {
    assert((0x0f0f_0f0f_0f0f_0f0fu64 & 0x00ff_00ff_00ff_00ffu64) == 0x000f_000f_000f_000fu64)
        by (compute_only);
    assert(Bits::<64>::new(0x0f0f_0f0f_0f0f_0f0f).and(Bits::<64>::new(0x00ff_00ff_00ff_00ff)).uint()
        == 0x000f_000f_000f_000f);
}

/// Bitwise and is idempotent.
proof fn test_and_idempotent() {
    lemma2_to64();
    assert forall|a: Bits<64>| a.wf() implies #[trigger] a.and(a) == a by {
        assert(((a.x as u64) & (a.x as u64)) == (a.x as u64)) by (bit_vector);
    }
}

/// A slice reads the bits at the offset.
proof fn test_slice() {
    lemma2_to64();
    assert(Bits::<8>::new(0xab).slice::<4, 4>().uint() == 0xa);
    assert(Bits::<8>::new(0xab).slice::<0, 4>().uint() == 0xb);
}

/// A bit reads the one bit at the index.
proof fn test_bit() {
    lemma2_to64();
    assert(Bits::<4>::new(0b1010).bit(0).uint() == 0);
    assert(Bits::<4>::new(0b1010).bit(3).uint() == 1);
}

/// Addition wraps past the top of the width.
proof fn test_add() {
    lemma2_to64();
    assert(Bits::<4>::new(3).add(Bits::<4>::new(4)).uint() == 7);
    assert(Bits::<4>::new(0b1111).add(Bits::<4>::new(1)).uint() == 0);
}

/// Subtraction wraps below zero.
proof fn test_sub() {
    lemma2_to64();
    assert(Bits::<4>::new(7).sub(Bits::<4>::new(4)).uint() == 3);
    assert(Bits::<4>::new(0).sub(Bits::<4>::new(1)).uint() == 0b1111);
}

/// Adding an integer wraps, a negative one included.
proof fn test_add_int() {
    lemma2_to64();
    assert(Bits::<4>::new(0b1110).add_int(3).uint() == 1);
    assert(Bits::<4>::new(1).add_int(-3).uint() == 0b1110);
}

/// Subtracting an integer wraps, a negative one included.
proof fn test_sub_int() {
    lemma2_to64();
    assert(Bits::<4>::new(1).sub_int(3).uint() == 0b1110);
    assert(Bits::<4>::new(0b1110).sub_int(-3).uint() == 1);
}

} // verus!
