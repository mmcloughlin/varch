//! AArch64 instruction semantics, derived from Arm's pseudocode.
#![no_std]
#![forbid(unsafe_code)]
#![expect(
    missing_debug_implementations,
    reason = "spec-only crate defines ghost types that cannot implement Debug"
)]

pub mod bits;
pub mod execution;
mod generated;
pub mod integer;
pub mod machine;
pub mod prelude;
pub mod semantics;

pub use generated::{declarations, encodings};

use vstd::prelude::*;

verus! {

/// A value ASL defines only where a condition holds.
///
/// Verus has no partial functions, so the value is arbitrary where the
/// condition fails. ASL's division and remainder are one such case, defined
/// only on a positive divisor, and an asserted type conversion another,
/// defined only where the value meets its constraint.
pub open spec fn asserted<T>(holds: bool, v: T) -> T {
    if holds {
        v
    } else {
        arbitrary()
    }
}

/// The value of an unreachable path.
///
/// The value is arbitrary, taking whatever type is expected at its position.
pub open spec fn unreachable<T>() -> T {
    arbitrary()
}

#[cfg(verus_keep_ghost)]
mod spec_tests {
    use super::*;

    mod encodings;

    proof fn test_asserted() {
        assert(asserted(true, 3int) == 3);
        assert(asserted(false, 3int) == arbitrary::<int>());
    }

    proof fn test_unreachable() {
        assert(unreachable::<int>() == arbitrary::<int>());
    }

}

} // verus!
