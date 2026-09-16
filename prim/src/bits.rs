//! Width aliases: `bN` is an `N`-bit value, bounded by the largest value `N`
//! bits hold, backed by the smallest unsigned integer that fits it.
#![expect(
    non_camel_case_types,
    reason = "the bN width aliases use a conventional lowercase name"
)]

use crate::umax::{U8Max, U16Max};

pub type b1 = U8Max<{ (1 << 1) - 1 }>;
pub type b2 = U8Max<{ (1 << 2) - 1 }>;
pub type b3 = U8Max<{ (1 << 3) - 1 }>;
pub type b4 = U8Max<{ (1 << 4) - 1 }>;
pub type b5 = U8Max<{ (1 << 5) - 1 }>;
pub type b6 = U8Max<{ (1 << 6) - 1 }>;
pub type b7 = U8Max<{ (1 << 7) - 1 }>;
pub type b8 = U8Max<{ u8::MAX }>;
pub type b9 = U16Max<{ (1 << 9) - 1 }>;
pub type b10 = U16Max<{ (1 << 10) - 1 }>;
pub type b11 = U16Max<{ (1 << 11) - 1 }>;
pub type b12 = U16Max<{ (1 << 12) - 1 }>;
pub type b13 = U16Max<{ (1 << 13) - 1 }>;
pub type b14 = U16Max<{ (1 << 14) - 1 }>;
pub type b15 = U16Max<{ (1 << 15) - 1 }>;
pub type b16 = U16Max<{ u16::MAX }>;
