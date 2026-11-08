//! Immediate operand definitions.
use core::fmt;

use bidir::{
    LandsLeft, LandsRight, Mapping, RoundTripLeft, RoundTripRight, SpecMapping, TotalBackward,
    WellFormed,
};
use prim::{BaseType, b1, b6};
use vstd::pervasive::unreached;
use vstd::prelude::*;

use crate::printer::ToSymbol;

verus! {

/// `HighestSetBitNZ` of a non-zero `bits(7)`: the index of its highest set bit.
spec fn spec_highest_set_bit_nz(x: u64) -> u64 {
    if x & 0x40 != 0 {
        6
    } else if x & 0x20 != 0 {
        5
    } else if x & 0x10 != 0 {
        4
    } else if x & 0x08 != 0 {
        3
    } else if x & 0x04 != 0 {
        2
    } else {
        1
    }
}

/// `HighestSetBitNZ` of a non-zero `bits(7)`: the index of its highest set bit.
fn highest_set_bit_nz(x: u64) -> u64
    returns
        spec_highest_set_bit_nz(x),
{
    if x & 0x40 != 0 {
        6
    } else if x & 0x20 != 0 {
        5
    } else if x & 0x10 != 0 {
        4
    } else if x & 0x08 != 0 {
        3
    } else if x & 0x04 != 0 {
        2
    } else {
        1
    }
}

/// `Ones{k}`, zero-extended to 64 bits.
spec fn spec_ones(k: u64) -> u64 {
    if k >= 64 {
        u64::MAX
    } else {
        !(u64::MAX << k)
    }
}

/// `Ones{k}`, zero-extended to 64 bits.
fn ones(k: u64) -> u64
    returns
        spec_ones(k),
{
    if k >= 64 {
        u64::MAX
    } else {
        !(u64::MAX << k)
    }
}

/// `ROR` of an element of `esize` bits by `r`.
spec fn spec_ror(x: u64, r: u64, esize: u64) -> u64 {
    if r == 0 {
        x
    } else {
        ((x >> r) | (x << (esize - r) as u64)) & spec_ones(esize)
    }
}

/// `ROR` of an element of `esize` bits by `r`.
fn ror(x: u64, r: u64, esize: u64) -> u64
    requires
        r < esize <= 64,
    returns
        spec_ror(x, r, esize),
{
    if r == 0 {
        x
    } else {
        ((x >> r) | (x << (esize - r))) & ones(esize)
    }
}

/// `Replicate{M}` of an element of `esize` bits.
spec fn spec_replicate(x: u64, esize: u64, m: u64) -> u64
    decreases 128 - esize,
{
    if 1 <= esize && esize < m && m <= 64 {
        spec_replicate(x | (x << esize), (esize * 2) as u64, m)
    } else {
        x
    }
}

/// `Replicate{M}` of an element of `esize` bits.
fn replicate(x: u64, esize: u64, m: u64) -> u64
    returns
        spec_replicate(x, esize, m),
    decreases 128 - esize,
{
    if 1 <= esize && esize < m && m <= 64 {
        replicate(x | (x << esize), esize * 2, m)
    } else {
        x
    }
}

/// The bitmask `DecodeBitMasks{M}` gives a logical immediate's `N`, `imms`
/// and `immr`.
///
/// `None` where it reaches `Undefined()`. Arm's function also decodes the
/// bitfield instructions' masks. This transcribes only what a logical immediate
/// uses.
pub closed spec fn spec_decode_bit_masks(m: u64, n: u64, imms: u64, immr: u64) -> Option<u64>
    recommends
        m == 64 || (m == 32 && n == 0),
{
    // if immN::NOT(imms) == '000000x' then Undefined(); end;
    let not_imms = (n << 6u64) | (!imms & 0x3f);
    if not_imms < 2 {
        None
    } else {
        // let len : integer{} = HighestSetBitNZ(immN::NOT(imms));
        let len = spec_highest_set_bit_nz(not_imms);
        // assert 2 <= (2^len) && (2^len) <= M;
        // levels = ZeroExtend{6}(Ones{len});
        let levels = spec_ones(len);
        // if immediate && (imms AND levels) == levels then Undefined(); end;
        if imms & levels == levels {
            None
        } else {
            // let s : integer{} = UInt(imms AND levels);
            let s = imms & levels;
            // let r : integer{} = UInt(immr AND levels);
            let r = immr & levels;
            // let esize : integer{} = 1 << len;
            let esize = 1u64 << len;
            // let welem : bits(esize) = ZeroExtend{}(Ones{s + 1});
            let welem = spec_ones((s + 1) as u64);
            // let wmask : bits(M) = Replicate{}(ROR(welem, r));
            Some(spec_replicate(spec_ror(welem, r, esize), esize, m))
        }
    }
}

/// The bitmask `DecodeBitMasks{M}` gives a logical immediate's `N`, `imms`
/// and `immr`.
///
/// `None` where it reaches `Undefined()`. Arm's function also decodes the
/// bitfield instructions' masks. This transcribes only what a logical immediate
/// uses.
fn decode_bit_masks(m: u64, n: u64, imms: u64, immr: u64) -> Option<u64>
    requires
        m == 64 || (m == 32 && n == 0),
    returns
        spec_decode_bit_masks(m, n, imms, immr),
{
    // if immN::NOT(imms) == '000000x' then Undefined(); end;
    let not_imms = (n << 6u64) | (!imms & 0x3f);
    if not_imms < 2 {
        None
    } else {
        // let len : integer{} = HighestSetBitNZ(immN::NOT(imms));
        let len = highest_set_bit_nz(not_imms);
        // assert 2 <= (2^len) && (2^len) <= M;
        //
        // At `M` 32, `N` is zero, which clears bit 6.
        assert(n == 0 ==> not_imms & 0x40 == 0) by (bit_vector)
            requires
                not_imms == (n << 6u64) | (!imms & 0x3f),
        ;
        assert(2 <= 1u64 << len <= m) by (bit_vector)
            requires
                1 <= len <= 6,
                m == 64 || (m == 32 && len <= 5),
        ;
        // levels = ZeroExtend{6}(Ones{len});
        let levels = ones(len);
        // if immediate && (imms AND levels) == levels then Undefined(); end;
        if imms & levels == levels {
            None
        } else {
            // let s : integer{} = UInt(imms AND levels);
            let s = imms & levels;
            // let r : integer{} = UInt(immr AND levels);
            let r = immr & levels;
            // let esize : integer{} = 1 << len;
            let esize = 1u64 << len;
            // The masks keep `s` and `r` within an element.
            assert(s < 64 && r < esize <= 64) by (bit_vector)
                requires
                    1 <= len <= 6,
                    levels == !(u64::MAX << len),
                    s == imms & levels,
                    r == immr & levels,
                    esize == 1u64 << len,
            ;
            // let welem : bits(esize) = ZeroExtend{}(Ones{s + 1});
            let welem = ones(s + 1);
            // let wmask : bits(M) = Replicate{}(ROR(welem, r));
            Some(replicate(ror(welem, r, esize), esize, m))
        }
    }
}

/// A 64-bit logical immediate: a bitmask encoded in `N`, `immr` and `imms`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogicalImmediate64 {
    n: b1,
    immr: b6,
    imms: b6,
}

impl LogicalImmediate64 {
    #[verifier::type_invariant]
    closed spec fn inv(self) -> bool {
        self.wf()
    }

    /// The `N` field.
    pub closed spec fn spec_n(self) -> b1 {
        self.n
    }

    /// The `immr` field.
    pub closed spec fn spec_immr(self) -> b6 {
        self.immr
    }

    /// The `imms` field.
    pub closed spec fn spec_imms(self) -> b6 {
        self.imms
    }

    /// The logical immediate the fields encode.
    ///
    /// `None` if the fields do not define a logical immediate.
    pub closed spec fn spec_new(n: b1, immr: b6, imms: b6) -> Option<Self> {
        if spec_decode_bit_masks(64, n@ as u64, imms@ as u64, immr@ as u64) is Some {
            Some(LogicalImmediate64 { n, immr, imms })
        } else {
            None
        }
    }

    /// The logical immediate the fields encode.
    ///
    /// `None` if the fields do not define a logical immediate.
    pub fn new(n: b1, immr: b6, imms: b6) -> Option<Self>
        returns
            Self::spec_new(n, immr, imms),
    {
        let decoded = decode_bit_masks(
            64,
            u64::from(n.value()),
            u64::from(imms.value()),
            u64::from(immr.value()),
        );
        if decoded.is_some() {
            Some(LogicalImmediate64 { n, immr, imms })
        } else {
            None
        }
    }

    /// The bitmask.
    pub closed spec fn spec_value(self) -> u64 {
        spec_decode_bit_masks(64, self.n@ as u64, self.imms@ as u64, self.immr@ as u64).unwrap()
    }

    /// The bitmask.
    pub fn value(&self) -> u64
        returns
            self.spec_value(),
    {
        proof {
            use_type_invariant(self);
        }
        let decoded = decode_bit_masks(
            64,
            u64::from(self.n.value()),
            u64::from(self.imms.value()),
            u64::from(self.immr.value()),
        );
        if let Some(value) = decoded {
            value
        } else {
            // The invariant rules out the fields the decode does not define.
            unreached()
        }
    }
}

impl WellFormed for LogicalImmediate64 {
    open spec fn wf(self) -> bool {
        &&& self.spec_n().wf()
        &&& self.spec_immr().wf()
        &&& self.spec_imms().wf()
        &&& spec_decode_bit_masks(
            64,
            self.spec_n()@ as u64,
            self.spec_imms()@ as u64,
            self.spec_immr()@ as u64,
        ) is Some
    }
}

/// The mapping between the `N`, `immr` and `imms` fields and the 64-bit
/// logical immediate they encode.
#[derive(Debug)]
pub struct EncdecLogicalImmediate64;

impl SpecMapping for EncdecLogicalImmediate64 {
    type Left = (b1, b6, b6);

    type Right = LogicalImmediate64;

    closed spec fn spec_forward(fields: (b1, b6, b6)) -> Option<LogicalImmediate64> {
        let (n, immr, imms) = fields;
        LogicalImmediate64::spec_new(n, immr, imms)
    }

    closed spec fn spec_back(imm: LogicalImmediate64) -> Option<(b1, b6, b6)> {
        Some((imm.n, imm.immr, imm.imms))
    }
}

impl Mapping for EncdecLogicalImmediate64 {
    fn forward(fields: (b1, b6, b6)) -> Option<LogicalImmediate64> {
        let (n, immr, imms) = fields;
        LogicalImmediate64::new(n, immr, imms)
    }

    fn back(imm: LogicalImmediate64) -> Option<(b1, b6, b6)> {
        Some((imm.n, imm.immr, imm.imms))
    }
}

impl RoundTripLeft for EncdecLogicalImmediate64 {
    proof fn round_trip_left(fields: (b1, b6, b6)) {
    }
}

impl RoundTripRight for EncdecLogicalImmediate64 {
    proof fn round_trip_right(imm: LogicalImmediate64) {
    }
}

impl LandsRight for EncdecLogicalImmediate64 {
    proof fn lands_right(fields: (b1, b6, b6)) {
    }
}

impl LandsLeft for EncdecLogicalImmediate64 {
    proof fn lands_left(imm: LogicalImmediate64) {
    }
}

impl TotalBackward for EncdecLogicalImmediate64 {
    proof fn total_backward(imm: LogicalImmediate64) {
    }
}

/// A 32-bit logical immediate: a bitmask encoded in `immr` and `imms`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogicalImmediate32 {
    immr: b6,
    imms: b6,
}

impl LogicalImmediate32 {
    #[verifier::type_invariant]
    closed spec fn inv(self) -> bool {
        self.wf()
    }

    /// The `immr` field.
    pub closed spec fn spec_immr(self) -> b6 {
        self.immr
    }

    /// The `imms` field.
    pub closed spec fn spec_imms(self) -> b6 {
        self.imms
    }

    /// The logical immediate the fields encode.
    ///
    /// `None` if the fields do not define a logical immediate.
    pub closed spec fn spec_new(immr: b6, imms: b6) -> Option<Self> {
        if spec_decode_bit_masks(32, 0, imms@ as u64, immr@ as u64) is Some {
            Some(LogicalImmediate32 { immr, imms })
        } else {
            None
        }
    }

    /// The logical immediate the fields encode.
    ///
    /// `None` if the fields do not define a logical immediate.
    pub fn new(immr: b6, imms: b6) -> Option<Self>
        returns
            Self::spec_new(immr, imms),
    {
        let decoded = decode_bit_masks(32, 0, u64::from(imms.value()), u64::from(immr.value()));
        if decoded.is_some() {
            Some(LogicalImmediate32 { immr, imms })
        } else {
            None
        }
    }

    /// The bitmask.
    pub closed spec fn spec_value(self) -> u32 {
        (spec_decode_bit_masks(32, 0, self.imms@ as u64, self.immr@ as u64).unwrap()
            & 0xffff_ffff) as u32
    }

    /// The bitmask.
    pub fn value(&self) -> u32
        returns
            self.spec_value(),
    {
        proof {
            use_type_invariant(self);
        }
        let decoded = decode_bit_masks(
            32,
            0,
            u64::from(self.imms.value()),
            u64::from(self.immr.value()),
        );
        if let Some(value) = decoded {
            (value & 0xffff_ffff) as u32
        } else {
            // The invariant rules out the fields the decode does not define.
            unreached()
        }
    }
}

impl WellFormed for LogicalImmediate32 {
    open spec fn wf(self) -> bool {
        &&& self.spec_immr().wf()
        &&& self.spec_imms().wf()
        &&& spec_decode_bit_masks(32, 0, self.spec_imms()@ as u64, self.spec_immr()@ as u64) is Some
    }
}

/// The mapping between the `immr` and `imms` fields and the 32-bit logical
/// immediate they encode.
#[derive(Debug)]
pub struct EncdecLogicalImmediate32;

impl SpecMapping for EncdecLogicalImmediate32 {
    type Left = (b6, b6);

    type Right = LogicalImmediate32;

    closed spec fn spec_forward(fields: (b6, b6)) -> Option<LogicalImmediate32> {
        let (immr, imms) = fields;
        LogicalImmediate32::spec_new(immr, imms)
    }

    closed spec fn spec_back(imm: LogicalImmediate32) -> Option<(b6, b6)> {
        Some((imm.immr, imm.imms))
    }
}

impl Mapping for EncdecLogicalImmediate32 {
    fn forward(fields: (b6, b6)) -> Option<LogicalImmediate32> {
        let (immr, imms) = fields;
        LogicalImmediate32::new(immr, imms)
    }

    fn back(imm: LogicalImmediate32) -> Option<(b6, b6)> {
        Some((imm.immr, imm.imms))
    }
}

impl RoundTripLeft for EncdecLogicalImmediate32 {
    proof fn round_trip_left(fields: (b6, b6)) {
    }
}

impl RoundTripRight for EncdecLogicalImmediate32 {
    proof fn round_trip_right(imm: LogicalImmediate32) {
    }
}

impl LandsRight for EncdecLogicalImmediate32 {
    proof fn lands_right(fields: (b6, b6)) {
    }
}

impl LandsLeft for EncdecLogicalImmediate32 {
    proof fn lands_left(imm: LogicalImmediate32) {
    }
}

impl TotalBackward for EncdecLogicalImmediate32 {
    proof fn total_backward(imm: LogicalImmediate32) {
    }
}

} // verus!
// Logical immediate encoding for AArch64.
//
// Based upon Dougall Johnson's "Bit-Twiddling: Optimising AArch64 Logical
// Immediate Encoding (and Decoding)" and accompanying code released into the
// public domain, as per CC0 license.
//
// https://dougallj.wordpress.com/2021/10/30/bit-twiddling-optimising-aarch64-logical-immediate-encoding-and-decoding/
// https://gist.github.com/dougallj/97d8621d4542ba31e004acc8075fac14
impl LogicalImmediate64 {
    /// The logical immediate whose bitmask is `val` if there is one.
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

        let imm = Self::new(
            b1::new(u8::from(n != 0))?,
            b6::new((immr & 0x3f) as u8)?,
            b6::new((imms & 0x3f) as u8)?,
        )?;

        // Keep the triple only if its bitmask is the value.
        if imm.value() == val { Some(imm) } else { None }
    }
}

impl LogicalImmediate32 {
    /// The logical immediate whose bitmask is `val` if there is one.
    pub fn from_u32(val: u32) -> Option<Self> {
        // A 32-bit logical immediate encodes exactly as the 64-bit immediate
        // formed by replicating the value into both halves, which always
        // yields N=0.
        let wide = (u64::from(val) << 32) | u64::from(val);
        let wide_imm = LogicalImmediate64::from_u64(wide)?;
        let imm = Self::new(wide_imm.immr, wide_imm.imms)?;

        // Keep the triple only if its bitmask is the value.
        if imm.value() == val { Some(imm) } else { None }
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
        Some(BitmaskSymbol(self.value()))
    }
}

impl ToSymbol for LogicalImmediate32 {
    type Symbol = BitmaskSymbol;

    fn to_symbol(&self) -> Option<BitmaskSymbol> {
        Some(BitmaskSymbol(u64::from(self.value())))
    }
}

#[cfg(test)]
mod tests {
    // The crate is `no_std`; the test harness links `std`.
    extern crate std;

    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn test_decodes_bitmasks_64() {
        let mut decoded = BTreeSet::new();
        let mut defined = 0;
        for n in 0..=1 {
            for immr in 0..=63 {
                for imms in 0..=63 {
                    let Some(imm) = LogicalImmediate64::new(
                        b1::new(n).unwrap(),
                        b6::new(immr).unwrap(),
                        b6::new(imms).unwrap(),
                    ) else {
                        continue;
                    };
                    decoded.insert(imm.value());
                    defined += 1;
                }
            }
        }
        assert_eq!(defined, 7680);
        assert_eq!(decoded, bitmasks(64));
    }

    #[test]
    fn test_encodes_bitmasks_64() {
        for bitmask in bitmasks(64) {
            let found = LogicalImmediate64::from_u64(bitmask);
            assert_eq!(
                found.as_ref().map(LogicalImmediate64::value),
                Some(bitmask),
                "{bitmask:#x}",
            );
        }
    }

    #[test]
    fn test_decodes_bitmasks_32() {
        let mut decoded = BTreeSet::new();
        let mut defined = 0;
        for immr in 0..=63 {
            for imms in 0..=63 {
                let Some(imm) =
                    LogicalImmediate32::new(b6::new(immr).unwrap(), b6::new(imms).unwrap())
                else {
                    continue;
                };
                decoded.insert(u64::from(imm.value()));
                defined += 1;
            }
        }
        assert_eq!(defined, 3648);
        assert_eq!(decoded, bitmasks(32));
    }

    #[test]
    fn test_encodes_bitmasks_32() {
        for bitmask in bitmasks(32) {
            let bitmask = u32::try_from(bitmask).unwrap();
            let found = LogicalImmediate32::from_u32(bitmask);
            assert_eq!(
                found.as_ref().map(LogicalImmediate32::value),
                Some(bitmask),
                "{bitmask:#x}",
            );
        }
    }

    #[test]
    fn test_rejects_zero_and_ones() {
        assert_eq!(LogicalImmediate64::from_u64(0), None);
        assert_eq!(LogicalImmediate64::from_u64(u64::MAX), None);
        assert_eq!(LogicalImmediate32::from_u32(0), None);
        assert_eq!(LogicalImmediate32::from_u32(u32::MAX), None);
    }

    /// Every bitmask a logical immediate of `width` bits can hold.
    ///
    /// Built from each element's size, run of ones and rotation, without
    /// the decode.
    fn bitmasks(width: u32) -> BTreeSet<u64> {
        let mut bitmasks = BTreeSet::new();
        let mut size = 2;
        while size <= width {
            for length in 1..size {
                // An element of `length` ones, repeated to fill 64 bits.
                let mut pattern = !(u64::MAX << length);
                let mut filled = size;
                while filled < 64 {
                    pattern |= pattern << filled;
                    filled *= 2;
                }

                // Each rotation within the element, cut to the width.
                for rotation in 0..size {
                    bitmasks.insert(pattern.rotate_left(rotation) & (u64::MAX >> (64 - width)));
                }
            }
            size *= 2;
        }
        bitmasks
    }
}
