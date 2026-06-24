//! Refined operand-value primitives.
use vstd::arithmetic::div_mod::lemma_div_multiples_vanish_fancy;
use vstd::arithmetic::mul::{lemma_mul_is_commutative, lemma_mul_is_distributive_sub};
use vstd::arithmetic::power2::{lemma_pow2_adds, lemma_pow2_pos, pow2};
use vstd::bits::{
    lemma_low_bits_mask_values, lemma_u8_shr_is_div, lemma_u16_shr_is_div, lemma_u32_shr_is_div,
    low_bits_mask,
};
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

    /// Construct from a raw value, rejecting out-of-range inputs.
    pub fn new(v: u8) -> Option<Self>
        returns
            Self::spec_new(v),
    {
        if v <= MAX {
            Some(U8Max { v })
        } else {
            None
        }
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

pub fn encdec_u8max_fwd<const MAX: u8>(x: U8Max<MAX>) -> Option<u8>
    returns
        spec_encdec_u8max_fwd(x),
{
    Some(x.value())
}

pub fn encdec_u8max_back<const MAX: u8>(b: u8) -> Option<U8Max<MAX>>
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
/// Define a refined integer type holding an `N`-bit value, backed by an
/// unsigned integer and bounded by a type invariant.
macro_rules! bits_family {
    ($Ty:ident, $B:ident) => {
        verus! {

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $Ty<const N: u32> {
            pub(crate) v: $B,
        }

        impl<const N: u32> $Ty<N> {
            #[verifier::type_invariant]
            pub(crate) open spec fn inv(self) -> bool {
                self.v as nat <= low_bits_mask(N as nat)
            }

            /// The value.
            pub(crate) open spec fn view(self) -> $B {
                self.v
            }

            /// The value at runtime; guaranteed to fit `N` bits.
            pub(crate) fn value(self) -> (r: $B)
                ensures
                    r == self@,
                    r as nat <= low_bits_mask(N as nat),
            {
                proof {
                    use_type_invariant(self);
                }
                self.v
            }

            /// Spec twin of `from_bits`.
            pub(crate) open spec fn spec_from_bits(v: $B) -> Self
                recommends
                    v as nat <= low_bits_mask(N as nat),
            {
                $Ty { v }
            }

            /// Wrap a value the caller has proved fits `N` bits.
            pub(crate) fn from_bits(v: $B) -> Self
                requires
                    v as nat <= low_bits_mask(N as nat),
                returns
                    Self::spec_from_bits(v),
            {
                $Ty { v }
            }

            /// Construct from a raw value, rejecting inputs that exceed `N` bits.
            pub fn new(v: $B) -> (r: Option<Self>)
                requires
                    1 <= N <= <$B>::BITS,
                ensures
                    r is Some <==> (v as nat <= low_bits_mask(N as nat)),
            {
                let mask: $B = <$B>::MAX >> ((<$B>::BITS - N) as $B);
                proof {
                    Self::mask_eq(N);
                }
                if v <= mask {
                    Some($Ty { v })
                } else {
                    None
                }
            }

            /// `MAX >> (BITS - n)` equals the low `n` bits mask.
            proof fn mask_eq(n: u32)
                requires
                    1 <= n <= <$B>::BITS,
                ensures
                    (<$B>::MAX >> ((<$B>::BITS - n) as $B)) as nat == low_bits_mask(n as nat),
            {
                ::paste::paste! { [< lemma_ $B _shr_is_div >](<$B>::MAX, (<$B>::BITS - n) as $B); }
                lemma_pow2_adds(n as nat, (<$B>::BITS - n) as nat);
                lemma_pow2_pos((<$B>::BITS - n) as nat);
                lemma_pow2_pos(<$B>::BITS as nat);
                lemma_low_bits_mask_values();
                let a = pow2(n as nat) as int;
                let b = pow2((<$B>::BITS - n) as nat) as int;
                lemma_mul_is_distributive_sub(b, a, 1);
                lemma_mul_is_commutative(a, b);
                lemma_div_multiples_vanish_fancy(a - 1, b - 1, b);
            }
        }

        } // verus!
    };
}

bits_family!(BitsU8, u8);
bits_family!(BitsU16, u16);
bits_family!(BitsU32, u32);

/// Width aliases: `bN` is an `N`-bit value, backed by the smallest integer that holds it.
#[allow(non_camel_case_types)]
mod widths {
    use super::{BitsU8, BitsU16, BitsU32};

    pub type b1 = BitsU8<1>;
    pub type b2 = BitsU8<2>;
    pub type b3 = BitsU8<3>;
    pub type b4 = BitsU8<4>;
    pub type b5 = BitsU8<5>;
    pub type b6 = BitsU8<6>;
    pub type b7 = BitsU8<7>;
    pub type b8 = BitsU8<8>;
    pub type b9 = BitsU16<9>;
    pub type b10 = BitsU16<10>;
    pub type b11 = BitsU16<11>;
    pub type b12 = BitsU16<12>;
    pub type b13 = BitsU16<13>;
    pub type b14 = BitsU16<14>;
    pub type b15 = BitsU16<15>;
    pub type b16 = BitsU16<16>;
    pub type b17 = BitsU32<17>;
    pub type b18 = BitsU32<18>;
    pub type b19 = BitsU32<19>;
    pub type b20 = BitsU32<20>;
    pub type b21 = BitsU32<21>;
    pub type b22 = BitsU32<22>;
    pub type b23 = BitsU32<23>;
    pub type b24 = BitsU32<24>;
    pub type b25 = BitsU32<25>;
    pub type b26 = BitsU32<26>;
    pub type b27 = BitsU32<27>;
    pub type b28 = BitsU32<28>;
    pub type b29 = BitsU32<29>;
    pub type b30 = BitsU32<30>;
    pub type b31 = BitsU32<31>;
    pub type b32 = BitsU32<32>;
}

pub use widths::*;
