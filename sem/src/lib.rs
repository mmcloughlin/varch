//! The definitions an encoding's derived semantics are built from.
#![no_std]
#![forbid(unsafe_code)]
#![expect(
    missing_debug_implementations,
    reason = "spec-only crate defines ghost types that cannot implement Debug"
)]

pub mod bits;
pub mod execution;
pub mod integer;
pub mod machine;
pub mod prelude;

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

/// The value of a path the architecture says cannot be taken.
///
/// Arbitrary, since nothing reaches it to observe one. It stands where a value
/// is wanted, so it takes the type of that position rather than one of its own.
pub open spec fn unreachable<A>() -> A {
    arbitrary()
}

proof fn test_asserted() {
    assert(asserted(true, 3int) == 3);
    assert(asserted(false, 3int) == arbitrary::<int>());
}

proof fn test_unreachable() {
    assert(unreachable::<int>() == arbitrary::<int>());
}

} // verus!
