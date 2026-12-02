//! Arbitrary-width bitvectors, corresponding to ASL's `bits(N)`.
//!
//! The operations mirror ASL's own, so ASL pseudocode can be written in terms
//! of them.
use vstd::prelude::*;

verus! {

#[cfg(verus_keep_ghost)]
use vstd::{
    arithmetic::{
        div_mod::{
            lemma_add_mod_noop_right,
            lemma_div_basics,
            lemma_div_nonincreasing,
            lemma_fundamental_div_mod,
            lemma_mod_bound,
            lemma_mod_pos_bound,
            lemma_multiply_divide_lt,
            lemma_small_mod,
        },
        mul::{
            lemma_mul_basics,
            lemma_mul_inequality,
            lemma_mul_is_distributive_add_other_way,
            lemma_mul_is_distributive_sub,
            lemma_mul_is_distributive_sub_other_way,
            lemma_mul_strict_inequality,
        },
        power2::{lemma2_to64, lemma_pow2_adds, lemma_pow2_pos, lemma_pow2_strictly_increases, pow2},
    },
    bits::{
        lemma_u16_pow2_no_overflow,
        lemma_u16_shl_is_mul,
        lemma_u32_pow2_no_overflow,
        lemma_u32_shl_is_mul,
        lemma_u128_low_bits_mask_is_mod,
        lemma_u64_pow2_no_overflow,
        lemma_u64_shl_is_mul,
        lemma_u8_pow2_no_overflow,
        lemma_u8_shl_is_mul,
        lemma_unsigned_int_max_is_pow2_minus_1,
        low_bits_mask,
    },
};

/// A bitvector of `N` bits.
///
/// The underlying carrier is an unbounded natural number (Verus `nat`), so any
/// width can be represented.
pub ghost struct Bits<const N: u64> {
    pub x: nat,
}

impl<const N: u64> Bits<N> {
    /// The modulus of `N`-bit arithmetic, `2^N`.
    #[verifier::inline]
    pub open spec fn modulus() -> nat {
        pow2(N as nat)
    }

    /// Reports whether the value fits the width.
    pub open spec fn wf(self) -> bool {
        self.x < Bits::<N>::modulus()
    }

    /// The value holding the given bits.
    pub open spec fn new(x: nat) -> Bits<N>
        recommends
            x < Bits::<N>::modulus(),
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
        Bits::<N>::new(((v / pow2(OFF as nat) as int) % Bits::<N>::modulus() as int) as nat)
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

    /// Concatenating `L` zero bits below a value multiplies its signed value
    /// by `2^L`.
    pub proof fn lemma_concat_zeros_sint<const H: u64, const L: u64>(hi: Bits<H>)
        requires
            H + L == N,
            1 <= H,
        ensures
            Bits::<N>::concat::<H, L>(hi, Bits::<L>::zeros()).sint() == hi.sint() * pow2(L as nat),
    {
        let p = pow2(L as nat) as int;
        lemma_pow2_pos(L as nat);
        lemma_pow2_adds((H - 1) as nat, L as nat);
        lemma_pow2_adds(H as nat, L as nat);
        if hi.x >= pow2((H - 1) as nat) {
            lemma_mul_inequality(pow2((H - 1) as nat) as int, hi.x as int, p);
            lemma_mul_is_distributive_sub_other_way(p, hi.x as int, pow2(H as nat) as int);
        } else {
            lemma_mul_strict_inequality(hi.x as int, pow2((H - 1) as nat) as int, p);
        }
    }

    /// The value read as an unsigned integer (ASL's `UInt`).
    pub open spec fn uint(self) -> nat {
        self.x
    }

    /// The value read as a signed integer (ASL's `SInt`), taking the top bit
    /// as the sign.
    pub open spec fn sint(self) -> int
        recommends
            self.wf(),
    {
        if 1 <= N && self.x >= pow2((N - 1) as nat) {
            self.x - Bits::<N>::modulus()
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
    /// Faithful only up to 128 bits, the width of the native operation this
    /// casts to.
    pub open spec fn and(self, b: Bits<N>) -> Bits<N>
        recommends
            N <= 128,
            self.wf(),
            b.wf(),
    {
        Bits::<N>::new(((self.x as u128) & (b.x as u128)) as nat)
    }

    /// Bitwise and is well formed.
    pub proof fn lemma_and_wf(self, b: Bits<N>)
        requires
            N <= 128,
            self.wf(),
            b.wf(),
        ensures
            self.and(b).wf(),
    {
        lemma_unsigned_int_max_is_pow2_minus_1();
        if N < 128 {
            let x = self.x as u128;
            let y = b.x as u128;
            let m = low_bits_mask(N as nat) as u128;
            lemma_mask_is_identity(self.x, N);
            lemma_mask_is_identity(b.x, N);
            lemma_u128_low_bits_mask_is_mod(x & y, N as nat);
            assert(((x & y) & m) == ((x & m) & (y & m))) by (bit_vector);
        }
    }

    /// Bitwise or (ASL's `OR`). Computes `self | b`.
    ///
    /// Faithful only up to 128 bits, the width of the native operation this
    /// casts to.
    pub open spec fn or(self, b: Bits<N>) -> Bits<N>
        recommends
            N <= 128,
            self.wf(),
            b.wf(),
    {
        Bits::<N>::new(((self.x as u128) | (b.x as u128)) as nat)
    }

    /// Bitwise or is well formed.
    pub proof fn lemma_or_wf(self, b: Bits<N>)
        requires
            N <= 128,
            self.wf(),
            b.wf(),
        ensures
            self.or(b).wf(),
    {
        lemma_unsigned_int_max_is_pow2_minus_1();
        if N < 128 {
            let x = self.x as u128;
            let y = b.x as u128;
            let m = low_bits_mask(N as nat) as u128;
            lemma_mask_is_identity(self.x, N);
            lemma_mask_is_identity(b.x, N);
            lemma_u128_low_bits_mask_is_mod(x | y, N as nat);
            assert(((x | y) & m) == ((x & m) | (y & m))) by (bit_vector);
        }
    }

    /// Bitwise exclusive or (ASL's `XOR`). Computes `self ^ b`.
    ///
    /// Faithful only up to 128 bits, the width of the native operation this
    /// casts to.
    pub open spec fn xor(self, b: Bits<N>) -> Bits<N>
        recommends
            N <= 128,
            self.wf(),
            b.wf(),
    {
        Bits::<N>::new(((self.x as u128) ^ (b.x as u128)) as nat)
    }

    /// Bitwise exclusive or is well formed.
    pub proof fn lemma_xor_wf(self, b: Bits<N>)
        requires
            N <= 128,
            self.wf(),
            b.wf(),
        ensures
            self.xor(b).wf(),
    {
        lemma_unsigned_int_max_is_pow2_minus_1();
        if N < 128 {
            let x = self.x as u128;
            let y = b.x as u128;
            let m = low_bits_mask(N as nat) as u128;
            lemma_mask_is_identity(self.x, N);
            lemma_mask_is_identity(b.x, N);
            lemma_u128_low_bits_mask_is_mod(x ^ y, N as nat);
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
    pub open spec fn bit(self, i: nat) -> Bits<1>
        recommends
            i < N,
    {
        Bits::<1>::new((self.x / pow2(i)) % 2)
    }

    /// A single bit is well formed.
    pub proof fn lemma_bit_wf(self, i: nat)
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

    /// Adding an integer that keeps the value in range does not wrap.
    pub proof fn lemma_add_int_in_range(self, v: int)
        requires
            0 <= self.x + v < Bits::<N>::modulus(),
        ensures
            self.add_int(v) == Bits::<N>::new((self.x + v) as nat),
    {
        lemma2_to64();
        lemma_div_basics(self.x + v);
        lemma_small_mod((self.x + v) as nat, Bits::<N>::modulus());
    }

    /// Adding one integer and then another adds their sum.
    pub proof fn lemma_add_int_associative(self, a: int, b: int)
        ensures
            self.add_int(a).add_int(b) == self.add_int(a + b),
    {
        lemma2_to64();
        lemma_pow2_pos(N as nat);
        lemma_div_basics(self.x + a);
        lemma_div_basics(self.add_int(a).x + b);
        lemma_div_basics(self.x + a + b);
        lemma_add_mod_noop_right(b, self.x + a, Bits::<N>::modulus() as int);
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

    /// Logical shift left (ASL's `LSL`). Computes `self << s` within the width.
    ///
    /// A shift of the width or more leaves nothing.
    pub open spec fn lsl(self, s: nat) -> Bits<N> {
        Bits::<N>::trunc(self.x as int * pow2(s) as int)
    }

    /// A left shift is well formed.
    pub proof fn lemma_lsl_wf(self, s: nat)
        ensures
            self.lsl(s).wf(),
    {
        Bits::<N>::lemma_trunc_wf(self.x as int * pow2(s) as int);
    }

    /// A left shift by zero leaves a well-formed value unchanged.
    pub proof fn lemma_lsl_zero(self)
        requires
            self.wf(),
        ensures
            self.lsl(0) == self,
    {
        lemma2_to64();
        lemma_small_mod(self.x, Bits::<N>::modulus());
        lemma_mul_basics(self.x as int);
        lemma_div_basics(self.x as int);
    }

    /// Logical shift right (ASL's `LSR`). Computes `self >> s`, filling zero.
    ///
    /// A shift of the width or more leaves nothing.
    pub open spec fn lsr(self, s: nat) -> Bits<N>
        recommends
            self.wf(),
    {
        Bits::<N>::new(self.x / pow2(s))
    }

    /// A right shift of a well-formed value is well formed.
    pub proof fn lemma_lsr_wf(self, s: nat)
        requires
            self.wf(),
        ensures
            self.lsr(s).wf(),
    {
        lemma_pow2_pos(s);
        lemma_div_nonincreasing(self.x as int, pow2(s) as int);
    }

    /// Arithmetic shift right (ASL's `ASR`). Computes `self >> s`, filling the
    /// sign bit.
    ///
    /// The result reads as the signed value halved `s` times, rounding towards
    /// minus infinity. A shift of the width or more leaves the sign bit
    /// throughout.
    pub open spec fn asr(self, s: nat) -> Bits<N>
        recommends
            self.wf(),
    {
        Bits::<N>::trunc(self.sint() / pow2(s) as int)
    }

    /// An arithmetic shift is well formed.
    pub proof fn lemma_asr_wf(self, s: nat)
        ensures
            self.asr(s).wf(),
    {
        Bits::<N>::lemma_trunc_wf(self.sint() / pow2(s) as int);
    }

    /// Rotate right (ASL's `ROR`). Computes `self` moved down by `s`, with the
    /// bits leaving the bottom arriving at the top.
    ///
    /// Rotating by the width leaves the value alone, so only the remainder of
    /// the amount matters.
    pub open spec fn ror(self, s: nat) -> Bits<N>
        recommends
            1 <= N,
            self.wf(),
    {
        let k = s % (N as nat);
        Bits::<N>::new(self.x / pow2(k) + (self.x % pow2(k)) * pow2((N - k) as nat))
    }

    /// A rotate of a well-formed value is well formed.
    pub proof fn lemma_ror_wf(self, s: nat)
        requires
            1 <= N,
            self.wf(),
        ensures
            self.ror(s).wf(),
    {
        // A rotated value is the two halves concatenated, so this is the
        // bound `concat` proves: a quotient below the width the remainder is
        // scaled by, and a remainder below the rest.
        let k = s % (N as nat);
        lemma_mod_bound(s as int, N as int);
        lemma_pow2_pos((N - k) as nat);
        lemma_pow2_adds(k, (N - k) as nat);
        let r = self.x as int % pow2(k) as int;
        lemma_multiply_divide_lt(self.x as int, pow2(k) as int, pow2((N - k) as nat) as int);
        lemma_mul_inequality(r + 1, pow2(k) as int, pow2((N - k) as nat) as int);
        lemma_mul_is_distributive_add_other_way(pow2((N - k) as nat) as int, r, 1);
    }

    /// Zero extension (ASL's `ZeroExtend`). Computes `self` at `M` bits, with
    /// zeros above it.
    ///
    /// The caller must ensure the result is no narrower (`N <= M`).
    pub open spec fn zero_extend<const M: u64>(self) -> Bits<M>
        recommends
            N <= M,
            self.wf(),
    {
        Bits::<M>::new(self.x)
    }

    /// A zero extension is well formed.
    pub proof fn lemma_zero_extend_wf<const M: u64>(self)
        requires
            N <= M,
            self.wf(),
        ensures
            self.zero_extend::<M>().wf(),
    {
        if N < M {
            lemma_pow2_strictly_increases(N as nat, M as nat);
        }
    }

    /// Sign extension (ASL's `SignExtend`). Computes `self` at `M` bits, with
    /// the sign bit repeated above it.
    ///
    /// The caller must ensure the result is no narrower (`N <= M`).
    pub open spec fn sign_extend<const M: u64>(self) -> Bits<M>
        recommends
            N <= M,
            self.wf(),
    {
        Bits::<M>::trunc(self.sint())
    }

    /// A sign extension is well formed.
    pub proof fn lemma_sign_extend_wf<const M: u64>(self)
        ensures
            self.sign_extend::<M>().wf(),
    {
        Bits::<M>::lemma_trunc_wf(self.sint());
    }

    /// Adding a sign extension adds its signed value.
    pub proof fn lemma_add_sign_extend<const M: u64>(self, offset: Bits<M>)
        ensures
            self.add(offset.sign_extend::<N>()) == self.add_int(offset.sint()),
    {
        lemma2_to64();
        lemma_pow2_pos(N as nat);
        let m = Bits::<N>::modulus() as int;
        let s = offset.sint();
        lemma_div_basics(s);
        lemma_div_basics(self.x + s % m);
        lemma_div_basics(self.x + s);
        lemma_add_mod_noop_right(self.x as int, s, m);
    }

    /// Replication (ASL's `Replicate`).
    ///
    /// Repeats `self` `M / N` times.
    pub open spec fn replicate<const M: u64>(self) -> Bits<M>
        recommends
            1 <= N,
            M % N == 0,
            self.wf(),
    {
        Bits::<M>::new(self.repeat((M / N) as nat))
    }

    /// Concatenate `k` copies of the value.
    pub open spec fn repeat(self, k: nat) -> nat
        decreases k,
    {
        if k == 0 {
            0
        } else {
            self.repeat((k - 1) as nat) * pow2(N as nat) + self.x
        }
    }

    /// A repeated well-formed value fits within `k` times its width.
    proof fn lemma_repeat_bound(self, k: nat)
        requires
            self.wf(),
        ensures
            self.repeat(k) < pow2(N as nat * k),
        decreases k,
    {
        lemma2_to64();
        lemma_mul_basics(N as int);
        if k > 0 {
            let below = (N as nat * (k - 1)) as nat;
            let c = self.repeat((k - 1) as nat);
            self.lemma_repeat_bound((k - 1) as nat);
            lemma_mul_is_distributive_sub(N as int, k as int, 1);
            lemma_pow2_adds(below, N as nat);
            lemma_mul_inequality(c as int + 1, pow2(below) as int, pow2(N as nat) as int);
            lemma_mul_is_distributive_add_other_way(pow2(N as nat) as int, c as int, 1);
        }
    }

    /// A replication of a well-formed value is well formed.
    pub proof fn lemma_replicate_wf<const M: u64>(self)
        requires
            1 <= N,
            self.wf(),
        ensures
            self.replicate::<M>().wf(),
    {
        // The copies fill no more than the width.
        let k = (M / N) as nat;
        self.lemma_repeat_bound(k);
        lemma_fundamental_div_mod(M as int, N as int);
        lemma_mod_pos_bound(M as int, N as int);
        if N as nat * k < M {
            lemma_pow2_strictly_increases(N as nat * k, M as nat);
        }
    }

    /// A replication into its own width leaves a well-formed value unchanged.
    pub proof fn lemma_replicate_same_width(self)
        requires
            1 <= N,
            self.wf(),
        ensures
            self.replicate::<N>() == self,
    {
        lemma_div_basics(N as int);
        assert(self.repeat(1) == self.x) by {
            reveal_with_fuel(Bits::repeat, 2);
            lemma_mul_basics(pow2(N as nat) as int);
        }
    }

    /// The number of bits set (ASL's `BitCount`).
    pub open spec fn bit_count(self) -> nat {
        self.bit_count_below(N as nat)
    }

    /// The number of bits set below position `i`.
    pub open spec fn bit_count_below(self, i: nat) -> nat
        decreases i,
    {
        if i == 0 {
            0
        } else if self.bit((i - 1) as nat) == Bits::<1>::new(1) {
            self.bit_count_below((i - 1) as nat) + 1
        } else {
            self.bit_count_below((i - 1) as nat)
        }
    }

    /// The position of the highest set bit (ASL's `HighestSetBit`), or -1 where
    /// none is set.
    pub open spec fn highest_set_bit(self) -> int {
        self.highest_set_bit_below(N as nat)
    }

    /// The position of the highest set bit below position `i`, or -1 where none
    /// is set.
    pub open spec fn highest_set_bit_below(self, i: nat) -> int
        decreases i,
    {
        if i == 0 {
            -1
        } else if self.bit((i - 1) as nat) == Bits::<1>::new(1) {
            (i - 1) as int
        } else {
            self.highest_set_bit_below((i - 1) as nat)
        }
    }
}

/// Masking a value that fits the width leaves it unchanged.
proof fn lemma_mask_is_identity(x: nat, n: u64)
    requires
        n < 128,
        x < pow2(n as nat),
    ensures
        ((x as u128) & (low_bits_mask(n as nat) as u128)) == (x as u128),
{
    lemma_unsigned_int_max_is_pow2_minus_1();
    lemma_pow2_strictly_increases(n as nat, 128);
    lemma_u128_low_bits_mask_is_mod(x as u128, n as nat);
    lemma_small_mod(x, pow2(n as nat));
}

} // verus!
/// Define a lemma that a left shift at a native width is `<<` on the unsigned
/// integer of that width.
macro_rules! lemma_lsl {
    ($name:ident, $bits:literal, $uN:ty, $shl_is_mul_mod:ident) => {
        verus! {

        impl Bits<$bits> {
            #[doc = concat!(
                "A left shift at ", stringify!($bits), " bits is `<<` on `", stringify!($uN), "`."
            )]
            pub broadcast proof fn $name(self, s: nat)
                requires
                    self.wf(),
                    s < $bits,
                ensures
                    #[trigger] self.lsl(s) == Bits::<$bits>::new(
                        ((self.x as $uN) << (s as $uN)) as nat,
                    ),
            {
                lemma2_to64();
                $shl_is_mul_mod(self.x as $uN, s as $uN);
                lemma_div_basics(self.x as int * pow2(s) as int);
            }
        }

        } // verus!
    };
}

lemma_lsl!(lemma_lsl_u8, 8, u8, lemma_u8_shl_is_mul_mod);
lemma_lsl!(lemma_lsl_u16, 16, u16, lemma_u16_shl_is_mul_mod);
lemma_lsl!(lemma_lsl_u32, 32, u32, lemma_u32_shl_is_mul_mod);
lemma_lsl!(lemma_lsl_u64, 64, u64, lemma_u64_shl_is_mul_mod);

/// Define a lemma that bitwise not at a native width is `!` on the unsigned
/// integer of that width.
macro_rules! lemma_not {
    ($name:ident, $bits:literal, $uN:ty) => {
        verus! {

        impl Bits<$bits> {
            #[doc = concat!(
                "Bitwise not at ", stringify!($bits), " bits is `!` on `", stringify!($uN), "`."
            )]
            pub broadcast proof fn $name(self)
                requires
                    self.wf(),
                ensures
                    #[trigger] self.not() == Bits::<$bits>::new(!(self.x as $uN) as nat),
            {
                lemma2_to64();
                let x = self.x as $uN;
                assert(!x == <$uN>::MAX - x) by (bit_vector);
            }
        }

        } // verus!
    };
}

lemma_not!(lemma_not_u8, 8, u8);
lemma_not!(lemma_not_u16, 16, u16);
lemma_not!(lemma_not_u32, 32, u32);
lemma_not!(lemma_not_u64, 64, u64);

/// Define a lemma that a concatenation into a native width is `(hi << L) | lo`
/// on the unsigned integer of that width.
macro_rules! lemma_concat {
    ($name:ident, $bits:literal, $uN:ty, $shl_is_mul:ident, $pow2_no_overflow:ident) => {
        verus! {

        impl Bits<$bits> {
            #[doc = concat!(
                "A concatenation into ", stringify!($bits), " bits is `(hi << L) | lo` on `",
                stringify!($uN), "`."
            )]
            pub broadcast proof fn $name<const H: u64, const L: u64>(hi: Bits<H>, lo: Bits<L>)
                requires
                    H + L == $bits,
                    0 < L < $bits,
                    hi.wf(),
                    lo.wf(),
                ensures
                    #[trigger] Bits::<$bits>::concat::<H, L>(hi, lo) == Bits::<$bits>::new(
                        (((hi.x as $uN) << (L as $uN)) | (lo.x as $uN)) as nat,
                    ),
            {
                // Read both parts and the shift as native integers.
                lemma2_to64();
                $pow2_no_overflow(H as nat);
                $pow2_no_overflow(L as nat);
                let h = hi.x as $uN;
                let l = lo.x as $uN;
                let p = pow2(L as nat) as $uN;
                let sh = L as $uN;

                // Shift the high part, which does not overflow.
                lemma_pow2_adds(H as nat, L as nat);
                lemma_mul_strict_inequality(h as int, pow2(H as nat) as int, p as int);
                $shl_is_mul(h, sh);

                // Add the low part below it.
                $shl_is_mul(1, sh);
                assert((h << sh) | l == (h << sh) + l) by (bit_vector)
                    requires
                        0 < sh < $bits,
                        l < p,
                        p == (1 as $uN) << sh,
                ;
            }
        }

        } // verus!
    };
}

lemma_concat!(
    lemma_concat_u8,
    8,
    u8,
    lemma_u8_shl_is_mul,
    lemma_u8_pow2_no_overflow
);
lemma_concat!(
    lemma_concat_u16,
    16,
    u16,
    lemma_u16_shl_is_mul,
    lemma_u16_pow2_no_overflow
);
lemma_concat!(
    lemma_concat_u32,
    32,
    u32,
    lemma_u32_shl_is_mul,
    lemma_u32_pow2_no_overflow
);
lemma_concat!(
    lemma_concat_u64,
    64,
    u64,
    lemma_u64_shl_is_mul,
    lemma_u64_pow2_no_overflow
);

/// Define a lemma that a sign extension from one native width to a wider one is
/// an `as` cast through the narrower signed type.
macro_rules! lemma_sign_extend {
    ($name:ident, $bits:literal, $uN:ty, $iN:ty, $to_bits:literal, $to_uN:ty) => {
        verus! {

        impl Bits<$bits> {
            #[doc = concat!(
                "A sign extension from ", stringify!($bits), " to ", stringify!($to_bits),
                " bits is an `as` cast through `", stringify!($iN), "`."
            )]
            pub broadcast proof fn $name(self)
                requires
                    self.wf(),
                ensures
                    #[trigger] self.sign_extend::<$to_bits>() == Bits::<$to_bits>::new(
                        (self.x as $uN as $iN as $to_uN) as nat,
                    ),
            {
                lemma2_to64();
                lemma_div_basics(self.sint());
                let x = self.x as $uN;
                if self.x >= pow2(($bits - 1) as nat) {
                    assert(
                        (x as $iN as $to_uN)
                            == (x as $to_uN) + (<$to_uN>::MAX - <$uN>::MAX as $to_uN)
                    ) by (bit_vector)
                        requires
                            x > <$iN>::MAX as $uN,
                    ;
                } else {
                    assert((x as $iN as $to_uN) == (x as $to_uN)) by (bit_vector)
                        requires
                            x <= <$iN>::MAX as $uN,
                    ;
                }
            }
        }

        } // verus!
    };
}

lemma_sign_extend!(lemma_sign_extend_u8_u16, 8, u8, i8, 16, u16);
lemma_sign_extend!(lemma_sign_extend_u8_u32, 8, u8, i8, 32, u32);
lemma_sign_extend!(lemma_sign_extend_u8_u64, 8, u8, i8, 64, u64);
lemma_sign_extend!(lemma_sign_extend_u16_u32, 16, u16, i16, 32, u32);
lemma_sign_extend!(lemma_sign_extend_u16_u64, 16, u16, i16, 64, u64);
lemma_sign_extend!(lemma_sign_extend_u32_u64, 32, u32, i32, 64, u64);

/// Define a lemma that shifting left is multiplying by a power of two and
/// truncating.
macro_rules! lemma_shl_is_mul_mod {
    (
        $name:ident, $bits:literal, $uN:ty, $range:literal, $shl_is_mul:ident,
        $pow2_no_overflow:ident
    ) => {
        verus! {

        #[doc = concat!(
            "Shifting a `", stringify!($uN), "` left is multiplying by a power of two and ",
            "truncating to ", stringify!($bits), " bits."
        )]
        proof fn $name(x: $uN, s: $uN)
            requires
                s < $bits,
            ensures
                (x << s) as nat == (x as nat * pow2(s as nat)) % pow2($bits),
        {
            lemma2_to64();
            $pow2_no_overflow(s as nat);
            $shl_is_mul(1, s);
            let p = (1 as $uN) << s;
            assert(x << s == (x * p) % $range) by (bit_vector)
                requires
                    p == (1 as $uN) << s,
            ;
        }

        } // verus!
    };
}

lemma_shl_is_mul_mod!(
    lemma_u8_shl_is_mul_mod,
    8,
    u8,
    0x100,
    lemma_u8_shl_is_mul,
    lemma_u8_pow2_no_overflow
);
lemma_shl_is_mul_mod!(
    lemma_u16_shl_is_mul_mod,
    16,
    u16,
    0x1_0000,
    lemma_u16_shl_is_mul,
    lemma_u16_pow2_no_overflow
);
lemma_shl_is_mul_mod!(
    lemma_u32_shl_is_mul_mod,
    32,
    u32,
    0x1_0000_0000,
    lemma_u32_shl_is_mul,
    lemma_u32_pow2_no_overflow
);
lemma_shl_is_mul_mod!(
    lemma_u64_shl_is_mul_mod,
    64,
    u64,
    0x1_0000_0000_0000_0000,
    lemma_u64_shl_is_mul,
    lemma_u64_pow2_no_overflow
);

verus! {

#[cfg(verus_keep_ghost)]
mod spec_tests {
    use vstd::arithmetic::power::pow;
    use vstd::bits::lemma_low_bits_mask_values;
    use super::*;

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
        assert(Bits::<8>::concat(Bits::<4>::new(0b1010), Bits::<4>::new(0b0011)).uint()
            == 0b1010_0011);
    }

    /// A signed reading takes the top bit as the sign.
    proof fn test_sint() {
        lemma2_to64();
        assert(Bits::<4>::new(0b0011).sint() == 3);
        assert(Bits::<4>::new(0b1100).sint() == -4);
        assert(Bits::<0>::new(0).sint() == 0);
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
        assert((0b1100u128 & 0b1010u128) == 0b1000u128) by (compute_only);
        assert(Bits::<4>::new(0b1100).and(Bits::<4>::new(0b1010)).uint() == 0b1000);
    }

    /// Bitwise or keeps the bits either operand has.
    proof fn test_or() {
        assert((0b1100u128 | 0b1010u128) == 0b1110u128) by (compute_only);
        assert(Bits::<4>::new(0b1100).or(Bits::<4>::new(0b1010)).uint() == 0b1110);
    }

    /// Bitwise exclusive or keeps the bits exactly one operand has.
    proof fn test_xor() {
        assert((0b1100u128 ^ 0b1010u128) == 0b0110u128) by (compute_only);
        assert(Bits::<4>::new(0b1100).xor(Bits::<4>::new(0b1010)).uint() == 0b0110);
    }

    /// Bitwise and keeps the bits both operands have at 128 bits.
    proof fn test_and_at_128() {
        assert((0x0f0f_0f0f_0f0f_0f0f_0f0f_0f0f_0f0f_0f0fu128
            & 0x00ff_00ff_00ff_00ff_00ff_00ff_00ff_00ffu128)
            == 0x000f_000f_000f_000f_000f_000f_000f_000fu128) by (compute_only);
        assert(Bits::<128>::new(0x0f0f_0f0f_0f0f_0f0f_0f0f_0f0f_0f0f_0f0f).and(
            Bits::<128>::new(0x00ff_00ff_00ff_00ff_00ff_00ff_00ff_00ff),
        ).uint() == 0x000f_000f_000f_000f_000f_000f_000f_000f);
    }

    /// Bitwise and is idempotent.
    proof fn test_and_idempotent(a: Bits<64>)
        requires
            a.wf(),
    {
        lemma2_to64();
        assert(((a.x as u128) & (a.x as u128)) == (a.x as u128)) by (bit_vector);
        assert(a.and(a) == a);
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

    /// A left shift moves the bits up, emptying past the width.
    proof fn test_lsl() {
        lemma2_to64();
        assert(Bits::<8>::new(0b1001_0110).lsl(2).uint() == 0b0101_1000);
        assert(Bits::<8>::new(0b1001_0110).lsl(0).uint() == 0b1001_0110);
        assert(Bits::<8>::new(0b1001_0110).lsl(8).uint() == 0);
        assert(Bits::<8>::new(0b1001_0110).lsl(9).uint() == 0);
    }

    /// A right shift moves the bits down, emptying past the width.
    proof fn test_lsr() {
        lemma2_to64();
        assert(Bits::<8>::new(0b1001_0110).lsr(2).uint() == 0b0010_0101);
        assert(Bits::<8>::new(0b1001_0110).lsr(0).uint() == 0b1001_0110);
        assert(Bits::<8>::new(0b1001_0110).lsr(8).uint() == 0);
        assert(Bits::<8>::new(0b1001_0110).lsr(9).uint() == 0);
    }

    /// An arithmetic right shift moves the bits down, repeating the sign bit.
    proof fn test_asr() {
        broadcast use vstd::arithmetic::div_mod::group_div_basics;

        lemma2_to64();
        assert(Bits::<8>::new(0b1001_0110).asr(2).uint() == 0b1110_0101);
        assert(Bits::<8>::new(0b0001_0110).asr(2).uint() == 0b0000_0101);
        assert(Bits::<8>::new(0b1001_0110).asr(0).uint() == 0b1001_0110);
        assert(Bits::<8>::new(0b1001_0110).asr(8).uint() == 0b1111_1111);
        assert(Bits::<8>::new(0b1001_0110).asr(9).uint() == 0b1111_1111);
    }

    /// A rotate wraps the bits leaving the bottom around to the top.
    proof fn test_ror() {
        lemma2_to64();
        // Helper assertions required by the test assertions below.
        assert(2nat % 8nat == 2 && 0nat % 8nat == 0) by (compute_only);
        assert((8 - 2nat) as nat == 6nat && (8 - 0nat) as nat == 8nat) by (compute_only);
        assert(Bits::<8>::new(0b1001_0110).ror(2).uint() == 0b1010_0101);
        assert(Bits::<8>::new(0b1001_0110).ror(0).uint() == 0b1001_0110);
        assert(Bits::<8>::new(0b1001_0110).ror(8).uint() == 0b1001_0110);
        assert(Bits::<8>::new(0b1001_0110).ror(10).uint() == 0b1010_0101);
    }

    /// A zero extension leaves the width above empty.
    proof fn test_zero_extend() {
        lemma2_to64();
        assert(Bits::<8>::new(0b1001_0110).zero_extend::<16>().uint() == 0b1001_0110);
        assert(Bits::<9>::new(0b1_1111_0110).zero_extend::<64>().uint() == 0x1f6);
    }

    /// A sign extension repeats the sign bit into the width above.
    proof fn test_sign_extend() {
        broadcast use vstd::arithmetic::div_mod::group_div_basics;

        lemma2_to64();
        assert(Bits::<8>::new(0b1001_0110).sign_extend::<16>().uint() == 0b1111_1111_1001_0110);
        assert(Bits::<8>::new(0b0001_0110).sign_extend::<16>().uint() == 0b0000_0000_0001_0110);
        assert(Bits::<9>::new(0b1_1111_0110).sign_extend::<64>().uint() == 0xffff_ffff_ffff_fff6);
        assert(Bits::<9>::new(0b0_1111_0110).sign_extend::<64>().uint() == 0xf6);
    }

    /// A replication puts a copy of the value in each slot.
    proof fn test_replicate() {
        reveal(pow);
        assert(Bits::<4>::new(0b1010).replicate::<8>().uint() == 0b1010_1010) by (compute_only);
        assert(Bits::<1>::new(1).replicate::<8>().uint() == 0b1111_1111) by (compute_only);
        assert(Bits::<1>::new(0).replicate::<8>().uint() == 0) by (compute_only);
    }

    /// A replication fills 32 or 64 bits from any power-of-two width that fits.
    proof fn test_replicate_widths() {
        reveal(pow);
        assert(Bits::<64>::new(0x0123_4567_89ab_cdef).replicate::<64>().uint()
            == 0x0123_4567_89ab_cdef) by (compute_only);
        assert(Bits::<32>::new(0x89ab_cdef).replicate::<64>().uint() == 0x89ab_cdef_89ab_cdef)
            by (compute_only);
        assert(Bits::<16>::new(0xcdef).replicate::<64>().uint() == 0xcdef_cdef_cdef_cdef)
            by (compute_only);
        assert(Bits::<8>::new(0xa5).replicate::<64>().uint() == 0xa5a5_a5a5_a5a5_a5a5)
            by (compute_only);
        assert(Bits::<4>::new(0x9).replicate::<64>().uint() == 0x9999_9999_9999_9999)
            by (compute_only);
        assert(Bits::<2>::new(0b01).replicate::<64>().uint() == 0x5555_5555_5555_5555)
            by (compute_only);
        assert(Bits::<1>::new(1).replicate::<64>().uint() == 0xffff_ffff_ffff_ffff)
            by (compute_only);
        assert(Bits::<32>::new(0x89ab_cdef).replicate::<32>().uint() == 0x89ab_cdef)
            by (compute_only);
        assert(Bits::<16>::new(0xcdef).replicate::<32>().uint() == 0xcdef_cdef) by (compute_only);
        assert(Bits::<8>::new(0xa5).replicate::<32>().uint() == 0xa5a5_a5a5) by (compute_only);
        assert(Bits::<4>::new(0x9).replicate::<32>().uint() == 0x9999_9999) by (compute_only);
        assert(Bits::<2>::new(0b01).replicate::<32>().uint() == 0x5555_5555) by (compute_only);
        assert(Bits::<1>::new(1).replicate::<32>().uint() == 0xffff_ffff) by (compute_only);
    }

    /// The count of bits set is the number of ones.
    proof fn test_bit_count() {
        assert(Bits::<8>::new(0).bit_count() == 0) by (compute_only);
        assert(Bits::<8>::new(0xff).bit_count() == 8) by (compute_only);
        assert(Bits::<8>::new(0xa5).bit_count() == 4) by (compute_only);
        assert(Bits::<64>::new(0xffff_ffff_ffff_ffff).bit_count() == 64) by (compute_only);
    }

    /// The highest set bit is the position of the leftmost one, or -1 for zero.
    proof fn test_highest_set_bit() {
        assert(Bits::<64>::new(0).highest_set_bit() == -1) by (compute_only);
        assert(Bits::<64>::new(1).highest_set_bit() == 0) by (compute_only);
        assert(Bits::<64>::new(0x0000_0400_0000_0001).highest_set_bit() == 42) by (compute_only);
        assert(Bits::<64>::new(0xffff_ffff_ffff_ffff).highest_set_bit() == 63) by (compute_only);
        assert(Bits::<63>::new(0x4000_0000_0000_0000).highest_set_bit() == 62) by (compute_only);
        assert(Bits::<32>::new(0x8000_0000).highest_set_bit() == 31) by (compute_only);
        assert(Bits::<31>::new(0x0000_ffff).highest_set_bit() == 15) by (compute_only);
    }

}

} // verus!
