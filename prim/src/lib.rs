//! Primitive types with verified properties.
#![no_std]
#![forbid(unsafe_code)]

mod affine;
mod bits;
mod umax;

pub use affine::{
    AffineU8InU8, AffineU8InU8Repr, AffineU16InU8, AffineU16InU8Repr, AffineU16InU16,
    AffineU16InU16Repr, OffsetU8InU8, OffsetU8InU8Repr, OffsetU16InU8, OffsetU16InU8Repr,
    OffsetU16InU16, OffsetU16InU16Repr, ScaledU8InU8, ScaledU8InU8Repr, ScaledU16InU8,
    ScaledU16InU8Repr, ScaledU16InU16, ScaledU16InU16Repr, group_affine_lemmas,
};
pub use bits::{b1, b2, b3, b4, b5, b6, b7, b8, b9, b10, b11, b12, b13, b14, b15, b16};
pub use umax::{U8Max, U16Max, group_umax_lemmas};
