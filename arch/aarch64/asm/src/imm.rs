//! Immediate operand definitions.

use core::fmt;

use prim::{BaseType, b1, b6};

use crate::printer::ToSymbol;
use crate::types::{LogicalImmediate32, LogicalImmediate64};

// Logical immediate encoding and decoding for AArch64.
//
// Based upon Dougall Johnson's "Bit-Twiddling: Optimising AArch64 Logical
// Immediate Encoding (and Decoding)" and accompanying code released into the
// public domain, as per CC0 license.
//
// https://dougallj.wordpress.com/2021/10/30/bit-twiddling-optimising-aarch64-logical-immediate-encoding-and-decoding/
// https://gist.github.com/dougallj/97d8621d4542ba31e004acc8075fac14

impl LogicalImmediate64 {
    pub fn from_u64(val: u64) -> Option<Self> {
        // This encoding is not allowed to represent all-zero or all-one values.
        if val == 0 || val == !0 {
            return None;
        }

        // To detect an immediate that may be encoded in this scheme, we first
        // remove the right-rotate, by rotating such that the least significant
        // bit is a one and the most significant bit is a zero.
        //
        // We do this by clearing any trailing one bits, then counting the
        // trailing zeroes. This finds an "edge", where zero goes to one.
        // We then rotate the original value right by that amount, moving
        // the first one to the least significant bit.

        // clearTrailingOnes64(val) equivalent to val & (val + 1)
        let rotation = (val & (val.wrapping_add(1))).trailing_zeros();
        let normalized = val.rotate_right(rotation);

        // Now we have normalized the value, and determined the rotation, we can
        // determine "z" by counting the leading zeroes, and "o" by counting the
        // trailing ones.

        let zeroes = normalized.leading_zeros();
        let ones = (!normalized).trailing_zeros();
        let size = zeroes + ones;

        // Detect the repeating pattern (by comparing every repetition to the
        // one next to it, using rotate).
        if val.rotate_right(size) != val {
            return None;
        }

        // We do not need to further validate size to ensure it is a power of two
        // between 2 and 64. The only "minimal" patterns that can repeat to fill a
        // 64-bit value must have a length that is a factor of 64.

        // Finally, we encode the values. "rotation" is the amount we rotated
        // right by to "undo" the right-rotate encoded in immr, so must be
        // negated.

        let immr = rotation.wrapping_neg() & size.wrapping_sub(1);
        let imms = (size.wrapping_neg() << 1) | ones.wrapping_sub(1);
        let n = size >> 6;

        Some(Self {
            n: b1::new(u8::from(n != 0))?,
            immr: b6::new((immr & 0x3f) as u8)?,
            imms: b6::new((imms & 0x3f) as u8)?,
        })
    }

    pub fn value(&self) -> Option<u64> {
        // Fun way to generate the immediates with mask ^ (mask << S)
        const MASK_LOOKUP: [u64; 6] = [
            0xffffffffffffffff, // size = 64
            0x00000000ffffffff, // size = 32
            0x0000ffff0000ffff, // size = 16
            0x00ff00ff00ff00ff, // size = 8
            0x0f0f0f0f0f0f0f0f, // size = 4
            0x3333333333333333, // size = 2
        ];

        let n_bit = u32::from(self.n.value());
        let immr = u32::from(self.immr.value());
        let imms = u32::from(self.imms.value());

        let pattern = (n_bit << 6) | (!imms & 0x3f);

        // If pattern is 0 or a power of 2, it is invalid. wrapping_sub keeps
        // this panic-free when pattern is 0.
        if (pattern & pattern.wrapping_sub(1)) == 0 {
            return None;
        }

        let leading_zeroes = pattern.leading_zeros();

        // Safety check for lookup index
        if leading_zeroes < 25 {
            return None;
        }

        let imms_mask = 0x7fffffffu32 >> leading_zeroes;
        let mask = *MASK_LOOKUP.get((leading_zeroes - 25) as usize)?;
        let s = (imms + 1) & imms_mask;

        Some((mask ^ (mask << s)).rotate_right(immr))
    }
}

impl LogicalImmediate32 {
    pub fn from_u32(val: u32) -> Option<Self> {
        // A 32-bit logical immediate encodes exactly as the 64-bit immediate
        // formed by replicating the value into both halves, which always
        // yields N=0.
        let wide = (u64::from(val) << 32) | u64::from(val);
        let imm = LogicalImmediate64::from_u64(wide)?;
        if imm.n.value() != 0 {
            return None;
        }
        Some(Self {
            imms: imm.imms,
            immr: imm.immr,
        })
    }

    pub fn value(&self) -> Option<u32> {
        let imm = LogicalImmediate64 {
            n: b1::new(0)?,
            imms: self.imms,
            immr: self.immr,
        };
        Some((imm.value()? & 0xffff_ffff) as u32)
    }
}

/// Assembly representation of a logical immediate's bitmask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BitmaskSymbol(u64);

impl fmt::Display for BitmaskSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:#x}", self.0)
    }
}

impl ToSymbol for LogicalImmediate64 {
    type Symbol = BitmaskSymbol;

    fn to_symbol(&self) -> Option<BitmaskSymbol> {
        self.value().map(BitmaskSymbol)
    }
}

impl ToSymbol for LogicalImmediate32 {
    type Symbol = BitmaskSymbol;

    fn to_symbol(&self) -> Option<BitmaskSymbol> {
        self.value().map(u64::from).map(BitmaskSymbol)
    }
}

#[cfg(test)]
mod tests {
    // The crate is `no_std`; the test harness links `std`.
    extern crate std;

    use std::vec::Vec;

    use super::*;

    #[test]
    fn roundtrip_all_values() {
        let values = all_logical_immediate_values();
        for value in values {
            let imm = LogicalImmediate64::from_u64(value).expect("valid encoding");
            let round = imm.value().expect("valid decoding");
            assert_eq!(value, round);
        }
    }

    #[test]
    fn generates_5334_unique_values() {
        let values = all_logical_immediate_values();

        // Confirm expected number of values.
        assert_eq!(values.len(), 5334);

        // Confirm all values are unique.
        let mut unique_values = values.clone();
        unique_values.sort_unstable();
        unique_values.dedup();
        assert_eq!(values.len(), unique_values.len());
    }

    #[test]
    fn undefined_has_no_symbol() {
        // N 0 and imms 63 leave the element size undefined.
        let imm = LogicalImmediate64 {
            n: b1::new(0).expect("in range"),
            immr: b6::new(0).expect("in range"),
            imms: b6::new(63).expect("in range"),
        };
        assert_eq!(imm.value(), None);
        assert_eq!(imm.to_symbol(), None);
    }

    #[test]
    fn logical_immediate_32_cases() {
        // Spot-check the wrapper; the 64-bit kernel is exhaustively tested.
        for value in [0xffu32, 0x0f0f_0f0f, 0xffff_fffe, 0x3, 0xf000_000f] {
            let imm = LogicalImmediate32::from_u32(value).expect("valid encoding");
            assert_eq!(imm.value(), Some(value));
        }
        assert_eq!(LogicalImmediate32::from_u32(0), None);
        assert_eq!(LogicalImmediate32::from_u32(u32::MAX), None);
    }

    fn all_logical_immediate_values() -> Vec<u64> {
        let mut values = Vec::new();
        // Size of repeating pattern.
        for size in 1..=6 {
            let size = 1 << size;
            // Length of ones in the pattern.
            for length in 1..size {
                // Pattern with `length` ones.
                let mut pattern = !(!0u64 << length);
                // Repeated to fill 64 bits.
                let mut e = size;
                while e < 64 {
                    pattern |= pattern << e;
                    e *= 2;
                }
                // Rotate to generate all possible values.
                for rotation in 0..size {
                    let result = pattern.rotate_left(rotation);
                    values.push(result);
                }
            }
        }
        values
    }
}
