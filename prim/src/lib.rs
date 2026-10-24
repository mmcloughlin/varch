//! Primitive types with verified properties.
#![no_std]
#![forbid(unsafe_code)]

mod affine;
mod bits;
mod refined;
mod signed;
mod split;
mod umax;

pub use affine::{
    AffineU8InU8, AffineU8InU8Repr, AffineU16InU8, AffineU16InU8Repr, AffineU16InU16,
    AffineU16InU16Repr, OffsetU8InU8, OffsetU8InU8Repr, OffsetU16InU8, OffsetU16InU8Repr,
    OffsetU16InU16, OffsetU16InU16Repr, ScaledU8InU8, ScaledU8InU8Repr, ScaledU16InU8,
    ScaledU16InU8Repr, ScaledU16InU16, ScaledU16InU16Repr, group_affine_lemmas,
};
pub use bits::{
    b1, b2, b3, b4, b5, b6, b7, b8, b9, b10, b11, b12, b13, b14, b15, b16, b17, b18, b19, b20, b21,
    b22, b23, b24, b25, b26, b27, b28, b29, b30, b31, b32,
};
pub use refined::{And, BaseType, InRange, Not, Or, Predicate, Refined};
pub use signed::{
    SignedI16InU8, SignedI16InU8Repr, SignedI16InU16, SignedI16InU16Repr, SignedI32InU32,
    SignedI32InU32Repr, SignedI64InU32, SignedI64InU32Repr, group_signed_lemmas,
};
pub use umax::{U8Max, U16Max, U32Max, group_umax_lemmas};

// Re-export the external crates that exported macros depend on.
//
// Macros refer to external crates through `$crate`. The paths then resolve
// wherever the macros are invoked.
#[doc(hidden)]
pub mod __private {
    pub use bidir;
    pub use vstd;
}
