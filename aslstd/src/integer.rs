//! ASL's operations on unbounded integers.
use vstd::prelude::*;

verus! {

#[cfg(verus_keep_ghost)]
use crate::asserted;
#[cfg(verus_keep_ghost)]
use vstd::arithmetic::power2::pow2;

/// Integer absolute value (ASL's `Abs`).
pub open spec fn abs(x: int) -> int {
    vstd::math::abs(x) as int
}

/// Integer shift left (ASL's `<<`).
pub open spec fn shl(a: int, s: nat) -> int {
    // Implemented as a multiplication by a power of two, because Verus only
    // supports the `<<` operator on native integer types.
    a * pow2(s)
}

/// Division rounding towards minus infinity (ASL's `DIVRM`).
///
/// ASL defines this only at a positive divisor. Any other divisor results in an
/// arbitrary value.
pub open spec fn divrm(a: int, b: int) -> int {
    asserted(b > 0, a / b)
}

/// The remainder left by division rounding down (ASL's `MOD`).
///
/// Like division, ASL defines this only at a positive divisor. Any other
/// divisor results in an arbitrary value.
pub open spec fn modulo(a: int, b: int) -> int {
    asserted(b > 0, a % b)
}

#[cfg(verus_keep_ghost)]
mod spec_tests {
    use vstd::arithmetic::power2::lemma2_to64;
    use super::*;

    proof fn test_divrm() {
        assert(divrm(20, 3) == 6);
        assert(divrm(-20, 3) == -7);
    }

    proof fn test_divrm_nonpositive_divisor() {
        assert(divrm(20, -3) == arbitrary::<int>());
        assert(divrm(7, 0) == arbitrary::<int>());
    }

    proof fn test_modulo() {
        assert(modulo(20, 3) == 2);
        assert(modulo(-20, 3) == 1);
        assert(modulo(-20, 3) == -20 - 3 * divrm(-20, 3));
    }

    proof fn test_shl() {
        lemma2_to64();
        assert(shl(3, 4) == 48);
        assert(shl(-5, 2) == -20);
    }

    proof fn test_abs() {
        assert(abs(-3) == 3);
        assert(abs(3) == 3);
        assert(abs(0) == 0);
    }

}

} // verus!
