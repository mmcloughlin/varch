//! Typed representation of the `isaspec` format.

pub mod store;

use std::fmt::{self, Write};
use std::ops::RangeInclusive;
use std::str::FromStr;

use anyhow::{Context, Result, bail, ensure};
use heck::ToSnakeCase;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use strum::{EnumString, IntoStaticStr};

/// A target's specification.
#[derive(Debug)]
pub struct Specification {
    pub module: Module,
    pub mappings: Vec<Mapping>,
    pub syntax: Option<Syntax>,
}

/// A mapping as bidsl text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mapping {
    pub role: MappingRole,
    pub name: String,
    pub text: String,
}

/// What a mapping is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumString, IntoStaticStr)]
#[strum(serialize_all = "lowercase")]
pub enum MappingRole {
    /// Shared sub-mappings used across multiple encodings.
    Support,
    /// Per-entry encode/decode mapping.
    Encoding,
}

/// Manifest of the encodings semantics have been derived for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Semantics {
    pub derived_encodings: Vec<String>,
}

/// Bits in an instruction word.
///
/// A multiple of 8, from 8 to 64.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct WordWidth(u8);

impl WordWidth {
    /// A width of `bits`, if admissible.
    pub const fn new(bits: u8) -> Option<Self> {
        if bits != 0 && bits <= 64 && bits.is_multiple_of(8) {
            Some(Self(bits))
        } else {
            None
        }
    }

    /// The width in bits.
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// Mask covering the whole word.
    pub const fn mask(self) -> u64 {
        // A right shift, since a left shift by 64 overflows.
        u64::MAX >> (64 - self.0 as u32)
    }
}

impl TryFrom<u8> for WordWidth {
    type Error = anyhow::Error;

    fn try_from(bits: u8) -> Result<Self> {
        Self::new(bits)
            .with_context(|| format!("word width is not a multiple of 8 bits from 8 to 64: {bits}"))
    }
}

impl From<WordWidth> for u8 {
    fn from(width: WordWidth) -> Self {
        width.0
    }
}

/// An ISA defined by its instruction word width, named types,
/// per-encoding entries, and the decode tree that dispatches a word to
/// an entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Module {
    pub word_width: WordWidth,
    pub types: Vec<Type>,
    pub entries: Vec<Entry>,
    pub decode_tree: DecodeTree,
}

impl Module {
    /// The entry for the encoding named `name`, if any.
    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.name == name)
    }

    /// Reports whether the module has an entry for the encoding named `name`.
    pub fn has_entry(&self, name: &str) -> bool {
        self.entry(name).is_some()
    }
}

/// A named IR type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Type {
    Struct(StructType),
    Enum(EnumType),
    Custom(CustomType),
}

impl Type {
    /// The type's name, shared by every variant.
    pub fn name(&self) -> &str {
        match self {
            Self::Struct(s) => &s.name,
            Self::Enum(e) => &e.name,
            Self::Custom(c) => &c.name,
        }
    }
}

/// A named struct. Used as a [`Type`] or inline as an [`Entry`]'s IR.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructType {
    pub name: String,
    pub fields: Vec<Field>,
}

impl StructType {
    /// Look up a field by name.
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|field| field.name == name)
    }
}

/// A named enum.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnumType {
    pub name: String,
    pub variants: Vec<String>,
}

/// A named type defined outside the specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomType {
    pub name: String,
}

/// One concrete instruction encoding: bit layout paired with an
/// IR shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub name: String,
    pub encoding: Encoding,
    pub ir: StructType,
}

impl Entry {
    /// The identifier that names the entry's mapping file.
    pub fn ident(&self) -> String {
        self.name.to_snake_case()
    }
}

/// Bit-level layout of an instruction encoding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Encoding {
    pub segments: Vec<Segment>,
}

impl Encoding {
    /// Mask and value of the bits the encoding pins to a concrete
    /// value: `mask` covers every `0` or `1` bit, `value` carries
    /// the `1` bits.
    pub fn fixed(&self) -> Result<Fixed> {
        let mut fixed = Fixed::default();
        for segment in &self.segments {
            match segment {
                Segment::Field(_) => {}
                Segment::Fixed(slice) => fixed.merge(slice.fixed()?)?,
                Segment::Concat(concat) => fixed.merge(concat.fixed()?)?,
            }
        }
        Ok(fixed)
    }

    /// The fields of the encoding struct, in layout order.
    ///
    /// A field is a whole segment or a slice of a concatenation.
    pub fn fields(&self) -> Vec<&EncodingField> {
        let mut fields = Vec::new();
        for segment in &self.segments {
            fields.extend(segment.fields());
        }
        fields
    }

    /// Mutable references to the fields of the encoding struct, in layout order.
    pub fn fields_mut(&mut self) -> Vec<&mut EncodingField> {
        let mut fields = Vec::new();
        for segment in &mut self.segments {
            match segment {
                Segment::Field(field) => fields.push(field),
                Segment::Fixed(_) => {}
                Segment::Concat(concat) => fields.extend(concat.fields_mut()),
            }
        }
        fields
    }

    /// Look up a field of the encoding struct by name.
    pub fn field(&self, name: &str) -> Option<&EncodingField> {
        self.fields().into_iter().find(|field| field.name == name)
    }

    /// Look up a segment by name.
    pub fn segment(&self, name: &str) -> Option<&Segment> {
        self.segments
            .iter()
            .find(|segment| segment.name() == Some(name))
    }
}

/// A set of bits pinned to concrete values.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Fixed {
    /// Bits pinned to a concrete value.
    pub mask: u64,
    /// Concrete value of those bits.
    pub value: u64,
}

impl Fixed {
    /// Reports whether the two fix some bit to different values, so that no
    /// word has the fixed bits of both.
    pub fn conflicts_with(&self, other: &Fixed) -> bool {
        (self.mask & other.mask) & (self.value ^ other.value) != 0
    }

    /// The bits `pattern` fixes, its least-significant bit at `lsb`.
    pub fn placed(pattern: &BitPattern, lsb: u8) -> Result<Fixed> {
        let width = pattern.width();
        ensure!(
            u32::from(lsb) + u32::from(width) <= u64::BITS,
            "slice lsb={lsb} width={width} runs past a 64-bit word"
        );
        Ok(Fixed {
            mask: pattern.mask().unbounded_shl(lsb.into()),
            value: pattern.value().unbounded_shl(lsb.into()),
        })
    }

    /// Merge the bits `other` fixes.
    ///
    /// Errors if the two overlap.
    fn merge(&mut self, other: Fixed) -> Result<()> {
        let overlap = self.mask & other.mask;
        ensure!(overlap == 0, "slices overlap at bits {overlap:#x}");
        self.mask |= other.mask;
        self.value |= other.value;
        Ok(())
    }
}

/// A single bit of a [`BitPattern`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bit {
    /// Pinned to `0`.
    Zero,
    /// Pinned to `1`.
    One,
    /// Unconstrained.
    Any,
    /// Should-be-zero: recommended value `0`, but a decoder must accept
    /// either value. Serialized as `z`.
    ShouldBeZero,
    /// Should-be-one: recommended value `1`, but a decoder must accept
    /// either value. Serialized as `u`.
    ShouldBeOne,
}

impl Bit {
    fn to_char(self) -> char {
        match self {
            Bit::Zero => '0',
            Bit::One => '1',
            Bit::Any => 'x',
            Bit::ShouldBeZero => 'z',
            Bit::ShouldBeOne => 'u',
        }
    }

    /// Reports whether the bit is pinned to a value a decoder enforces.
    ///
    /// A should-be bit is not fixed: a decoder tolerates either value.
    pub fn is_fixed(self) -> bool {
        matches!(self, Bit::Zero | Bit::One)
    }

    /// Reports whether the bit is neither fixed nor should-be.
    fn is_unconstrained(self) -> bool {
        matches!(self, Bit::Any)
    }

    /// Reports whether the bit has a value an encoder writes and a decoder
    /// does not enforce.
    fn is_should_be(self) -> bool {
        matches!(self, Bit::ShouldBeZero | Bit::ShouldBeOne)
    }
}

impl TryFrom<char> for Bit {
    type Error = anyhow::Error;

    fn try_from(c: char) -> Result<Self> {
        Ok(match c {
            '0' => Bit::Zero,
            '1' => Bit::One,
            'x' => Bit::Any,
            'z' => Bit::ShouldBeZero,
            'u' => Bit::ShouldBeOne,
            _ => bail!("invalid bit-pattern character: {c:?}"),
        })
    }
}

/// An MSB-first bit pattern, at most 64 bits wide.
///
/// One character per bit: `0`/`1` pin a bit, `x` leaves it unconstrained,
/// and `z`/`u` mark a should-be-zero/should-be-one bit (recommended value,
/// decoder-tolerant). It serializes as the bare string (e.g. `"100x"`,
/// `"1u0"`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitPattern {
    bits: Vec<Bit>,
}

impl BitPattern {
    /// Build a pattern from its bits, most-significant first.
    ///
    /// Errors if wider than 64 bits, the widest instruction word the
    /// format admits.
    pub fn from_bits(bits: Vec<Bit>) -> Result<Self> {
        if bits.len() > 64 {
            bail!("bit pattern wider than 64 bits: {}", bits.len());
        }
        Ok(Self { bits })
    }

    /// A pattern of `width` unconstrained bits.
    pub fn any(width: u8) -> Result<Self> {
        Self::from_bits(vec![Bit::Any; usize::from(width)])
    }

    /// A pattern of `width` bits fixed to `value`.
    ///
    /// Errors if `value` does not fit in `width` bits.
    pub fn fixed(value: u64, width: u8) -> Result<Self> {
        ensure!(width <= 64, "bit pattern wider than 64 bits: {width}");
        ensure!(
            width == 64 || value >> width == 0,
            "value {value:#x} does not fit in {width} bits"
        );
        let bits = (0..width)
            .rev()
            .map(|bit| {
                if (value >> bit) & 1 == 1 {
                    Bit::One
                } else {
                    Bit::Zero
                }
            })
            .collect();
        Self::from_bits(bits)
    }

    /// The bits, most-significant first.
    pub fn bits(&self) -> &[Bit] {
        &self.bits
    }

    /// Number of bits.
    pub fn width(&self) -> u8 {
        u8::try_from(self.bits.len()).expect("from_bits caps width at 64 bits")
    }

    /// The bit at `index`, counted from the least significant, or `None`
    /// past the pattern's width.
    pub fn bit(&self, index: u8) -> Option<Bit> {
        self.bits.iter().rev().nth(usize::from(index)).copied()
    }

    /// Reports whether every bit is fixed.
    pub fn is_fixed(&self) -> bool {
        self.bits.iter().all(|b| b.is_fixed())
    }

    /// Reports whether no bit is fixed.
    pub fn is_free(&self) -> bool {
        self.bits.iter().all(|b| !b.is_fixed())
    }

    /// Reports whether every bit is unconstrained.
    pub fn is_unconstrained(&self) -> bool {
        self.bits.iter().all(|b| b.is_unconstrained())
    }

    /// Reports whether any bit is unconstrained.
    pub fn has_unconstrained_bit(&self) -> bool {
        self.bits.iter().any(|b| b.is_unconstrained())
    }

    /// Reports whether every bit is should-be.
    pub fn is_should_be(&self) -> bool {
        self.bits.iter().all(|b| b.is_should_be())
    }

    /// Mask of fixed bits, LSB-aligned: `1` where `0`/`1`, `0` where
    /// `x` or a should-be bit.
    pub fn mask(&self) -> u64 {
        self.bits
            .iter()
            .fold(0, |mask, b| (mask << 1) | u64::from(b.is_fixed()))
    }

    /// Pinned values, LSB-aligned: the `1` bits only.
    pub fn value(&self) -> u64 {
        self.bits
            .iter()
            .fold(0, |value, b| (value << 1) | u64::from(*b == Bit::One))
    }

    /// Reports whether `value` has the pattern's fixed bits.
    pub fn matches(&self, value: u64) -> bool {
        value & self.mask() == self.value()
    }

    /// The range of values matched by the pattern.
    ///
    /// Returns `None` if the pattern has gaps in the values it matches. The
    /// pattern has a range if it does not have a fixed bit below a free one:
    /// `11xxx` matches 24 to 31, but the values matching `x1x` have gaps.
    pub fn range(&self) -> Option<RangeInclusive<u64>> {
        // A mask with all free bits set.
        let free = self
            .bits
            .iter()
            .fold(0, |free, b| (free << 1) | u64::from(!b.is_fixed()));

        // Check whether all the free bits are in the low bits.
        if free.count_ones() != free.trailing_ones() {
            return None;
        }
        Some(self.value()..=self.value() | free)
    }

    /// The should-be footprint, LSB-aligned: `mask` marks the should-be
    /// bit positions and `value` carries their recommended values.
    /// `None` if no bit is should-be.
    pub fn should_be(&self) -> Option<Fixed> {
        let mut fixed = Fixed::default();
        for b in &self.bits {
            fixed.mask <<= 1;
            fixed.value <<= 1;
            match b {
                Bit::ShouldBeOne => {
                    fixed.mask |= 1;
                    fixed.value |= 1;
                }
                Bit::ShouldBeZero => fixed.mask |= 1,
                Bit::Zero | Bit::One | Bit::Any => {}
            }
        }
        if fixed.mask == 0 {
            return None;
        }
        Some(fixed)
    }

    /// The value an encoder writes to a wholly should-be field.
    ///
    /// `None` unless every bit is should-be.
    pub fn recommended(&self) -> Option<u64> {
        if !self.is_should_be() {
            return None;
        }
        self.should_be().map(|fixed| fixed.value)
    }
}

impl fmt::Display for BitPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for b in &self.bits {
            f.write_char(b.to_char())?;
        }
        Ok(())
    }
}

impl FromStr for BitPattern {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        Self::from_bits(s.chars().map(Bit::try_from).collect::<Result<_>>()?)
    }
}

impl Serialize for BitPattern {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for BitPattern {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// A bit pattern that fixes no bit.
///
/// Each bit is unconstrained or should-be, so a decoder accepts either value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "BitPattern", into = "BitPattern")]
pub struct FreePattern(BitPattern);

impl FreePattern {
    /// A pattern of `width` unconstrained bits.
    pub fn any(width: u8) -> Result<Self> {
        Ok(Self(BitPattern::any(width)?))
    }

    /// The pattern, as any pattern.
    pub fn as_pattern(&self) -> &BitPattern {
        &self.0
    }

    /// Number of bits.
    pub fn width(&self) -> u8 {
        self.0.width()
    }
}

impl TryFrom<BitPattern> for FreePattern {
    type Error = anyhow::Error;

    fn try_from(pattern: BitPattern) -> Result<Self> {
        ensure!(pattern.is_free(), "the pattern `{pattern}` fixes a bit");
        Ok(Self(pattern))
    }
}

impl From<FreePattern> for BitPattern {
    fn from(pattern: FreePattern) -> Self {
        pattern.0
    }
}

/// A bit pattern that fixes every bit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "BitPattern", into = "BitPattern")]
pub struct FixedPattern(BitPattern);

impl FixedPattern {
    /// A pattern of `width` bits fixed to `value`.
    ///
    /// Errors if `value` does not fit in `width` bits.
    pub fn new(value: u64, width: u8) -> Result<Self> {
        Ok(Self(BitPattern::fixed(value, width)?))
    }

    /// The pattern, as any pattern.
    pub fn as_pattern(&self) -> &BitPattern {
        &self.0
    }

    /// Number of bits.
    pub fn width(&self) -> u8 {
        self.0.width()
    }
}

impl TryFrom<BitPattern> for FixedPattern {
    type Error = anyhow::Error;

    fn try_from(pattern: BitPattern) -> Result<Self> {
        ensure!(
            pattern.is_fixed(),
            "the pattern `{pattern}` leaves a bit free"
        );
        Ok(Self(pattern))
    }
}

impl From<FixedPattern> for BitPattern {
    fn from(pattern: FixedPattern) -> Self {
        pattern.0
    }
}

/// One box of an encoding's layout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Segment {
    /// A box the encoding leaves free: a field of the encoding struct.
    Field(EncodingField),
    /// A box the encoding fixes.
    Fixed(FixedSlice),
    /// A box stated as the slices it concatenates.
    Concat(Concat),
}

impl Segment {
    /// The segment's name, which a field or a concatenation always has.
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Field(field) => Some(&field.name),
            Self::Fixed(slice) => slice.name.as_deref(),
            Self::Concat(concat) => Some(&concat.name),
        }
    }

    /// The segment's bit pattern.
    pub fn pattern(&self) -> Result<BitPattern> {
        match self {
            Self::Field(field) => Ok(field.value.as_pattern().clone()),
            Self::Fixed(slice) => Ok(slice.value.as_pattern().clone()),
            Self::Concat(concat) => concat.pattern(),
        }
    }

    /// The fields of the encoding struct the segment holds.
    pub fn fields(&self) -> Vec<&EncodingField> {
        match self {
            Self::Field(field) => vec![field],
            Self::Fixed(_) => Vec::new(),
            Self::Concat(concat) => concat.fields(),
        }
    }

    /// Reports whether the segment holds the field `name`.
    ///
    /// Either the segment itself has the name, or one of its fields does.
    pub fn holds(&self, name: &str) -> bool {
        if self.name() == Some(name) {
            return true;
        }
        self.fields().iter().any(|field| field.name == name)
    }

    /// The values the segment's fields take where the segment holds `value`.
    pub fn field_values(&self, value: u64) -> Result<Vec<u64>> {
        Ok(match self {
            Self::Field(_) => vec![value],
            Self::Fixed(_) => Vec::new(),
            Self::Concat(concat) => concat.field_values(value)?,
        })
    }

    /// The segment as a field of the encoding struct.
    pub fn as_field(&self) -> Option<&EncodingField> {
        match self {
            Self::Field(field) => Some(field),
            Self::Fixed(_) | Self::Concat(_) => None,
        }
    }

    /// The field with the same value as the segment.
    ///
    /// Returns the smallest field that fully represents the segment's value.
    /// Usually the field itself, but it may be smaller if the segment is a
    /// zero-extension of a field (concatenation with zeros).
    pub fn value_field(&self) -> Option<&EncodingField> {
        match self {
            Self::Field(field) => Some(field),
            Self::Fixed(_) => None,
            Self::Concat(concat) => concat.value_field(),
        }
    }
}

/// One slice of a concatenation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Slice {
    /// A slice the encoding leaves free: a field of the encoding struct.
    Field(EncodingField),
    /// A slice the encoding fixes.
    Fixed(FixedSlice),
}

impl Slice {
    /// The slice's bit pattern.
    pub fn pattern(&self) -> &BitPattern {
        match self {
            Self::Field(field) => field.value.as_pattern(),
            Self::Fixed(slice) => slice.value.as_pattern(),
        }
    }
}

/// A field of the encoding struct: a contiguous slice the encoding leaves
/// free.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EncodingField {
    /// LSB-based position of the field's least-significant bit.
    pub lsb: u8,
    pub name: String,
    /// MSB-first bit pattern. Its width is the field width.
    pub value: FreePattern,
    /// The field's type in the encoding struct.
    ///
    /// A type is provided when the architecture imposes constraints
    /// that can be expressed with a refined type. If absent, the type
    /// defaults to an unconstrained bits field.
    #[serde(rename = "ty", default, skip_serializing_if = "Option::is_none")]
    pub declared_ty: Option<SegmentType>,
}

impl EncodingField {
    /// The bits the field occupies, at its place in the word.
    ///
    /// Errors if it runs past a 64-bit word.
    pub fn placed_mask(&self) -> Result<u64> {
        let width = self.value.width();
        ensure!(
            u32::from(self.lsb) + u32::from(width) <= u64::BITS,
            "field {} at lsb {} width {width} runs past a 64-bit word",
            self.name,
            self.lsb,
        );
        Ok(bits_max(width)?.unbounded_shl(self.lsb.into()))
    }

    /// Reports whether the field's type admits `value`.
    pub fn admits(&self, value: u64) -> bool {
        match &self.declared_ty {
            Some(SegmentType::Bounded(bounded)) => value <= u64::from(bounded.max()),
            Some(SegmentType::Refined(Refined {
                predicate: Predicate::Excludes(Excludes { pattern }),
            })) => !pattern.matches(value),
            None => true,
        }
    }

    /// The pattern the field's type excludes, where a predicate refines it.
    pub fn excluded(&self) -> Option<&BitPattern> {
        match &self.declared_ty {
            Some(SegmentType::Refined(Refined {
                predicate: Predicate::Excludes(Excludes { pattern }),
            })) => Some(pattern),
            Some(SegmentType::Bounded(_)) | None => None,
        }
    }
}

/// A contiguous slice the encoding fixes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixedSlice {
    /// LSB-based position of the slice's least-significant bit.
    pub lsb: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// MSB-first bit pattern. Its width is the slice width.
    pub value: FixedPattern,
}

impl FixedSlice {
    /// The bits the slice fixes, at its place in the word.
    pub fn fixed(&self) -> Result<Fixed> {
        Fixed::placed(self.value.as_pattern(), self.lsb)
    }
}

/// A named box stated as the slices it concatenates: `hw` at `0x` is
/// `'0' : hw_0`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Concat {
    pub name: String,
    /// Most significant first.
    pub slices: Vec<Slice>,
}

impl Concat {
    /// The fields among the slices it concatenates.
    pub fn fields(&self) -> Vec<&EncodingField> {
        let mut fields = Vec::new();
        for slice in &self.slices {
            if let Slice::Field(field) = slice {
                fields.push(field);
            }
        }
        fields
    }

    /// The value each field holds where the concatenation holds `value`, most
    /// significant first.
    pub fn field_values(&self, value: u64) -> Result<Vec<u64>> {
        let mut values = Vec::new();
        let mut low = self.pattern()?.width();
        for slice in &self.slices {
            let width = slice.pattern().width();
            low -= width;
            if let Slice::Field(_) = slice {
                values.push((value >> low) & bits_max(width)?);
            }
        }
        Ok(values)
    }

    /// Mutable references to the fields among the slices it concatenates.
    pub fn fields_mut(&mut self) -> Vec<&mut EncodingField> {
        let mut fields = Vec::new();
        for slice in &mut self.slices {
            if let Slice::Field(field) = slice {
                fields.push(field);
            }
        }
        fields
    }

    /// The bits its slices fix.
    pub fn fixed(&self) -> Result<Fixed> {
        let mut fixed = Fixed::default();
        for slice in &self.slices {
            if let Slice::Fixed(slice) = slice {
                fixed.merge(slice.fixed()?)?;
            }
        }
        Ok(fixed)
    }

    /// The bit pattern its slices form end to end.
    pub fn pattern(&self) -> Result<BitPattern> {
        let mut bits = Vec::new();
        for slice in &self.slices {
            bits.extend_from_slice(slice.pattern().bits());
        }
        BitPattern::from_bits(bits)
    }

    /// The field with the same value as the concatenation.
    ///
    /// If the concatenation represents a zero-extension of a field, this
    /// returns that field.
    pub fn value_field(&self) -> Option<&EncodingField> {
        let [high @ .., Slice::Field(low)] = self.slices.as_slice() else {
            return None;
        };
        for slice in high {
            let Slice::Fixed(fixed) = slice else {
                return None;
            };
            if fixed.value.as_pattern().value() != 0 {
                return None;
            }
        }
        Some(low)
    }
}

/// The declared type of an encoding field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum SegmentType {
    Bounded(Bounded),
    Refined(Refined),
}

impl From<Bounded> for SegmentType {
    fn from(bounded: Bounded) -> Self {
        Self::Bounded(bounded)
    }
}

/// The bits of a field's width, narrowed by a predicate on their value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Refined {
    pub predicate: Predicate,
}

/// A static predicate on an encoding field's value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Predicate {
    Excludes(Excludes),
}

/// The value does not match a pattern: `!= 11xxx`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Excludes {
    pub pattern: BitPattern,
}

/// A named field within a struct.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: FieldType,
}

/// A field's type: either by-name to a [`Type`] or an inline primitive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FieldType {
    Named(String),
    Primitive(Primitive),
}

impl FieldType {
    pub fn bits(width: u8) -> Self {
        Self::Primitive(Primitive::bits(width))
    }

    /// The name of the [`Type`] a named field type refers to.
    pub fn as_named(&self) -> Option<&str> {
        match self {
            Self::Named(name) => Some(name),
            Self::Primitive(_) => None,
        }
    }
}

impl From<Primitive> for FieldType {
    fn from(primitive: Primitive) -> Self {
        Self::Primitive(primitive)
    }
}

/// An inline primitive field type.
///
/// Each set of values has one shape: a whole field is [`Bits`], a range
/// from zero is [`Bounded`], and any other arithmetic progression is a
/// [`Progression`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Primitive {
    Bits(Bits),
    Bounded(Bounded),
    Progression(Progression),
}

impl Primitive {
    pub fn bits(width: u8) -> Self {
        Self::Bits(Bits { width })
    }

    /// The primitive type of a signed `width`-bit value.
    pub fn signed(width: u8) -> Result<Self> {
        ensure!(
            (1..=64).contains(&width),
            "a signed field of {width} bits is not between 1 and 64 bits wide"
        );
        let max = i64::MAX >> (64 - width);
        Ok(Progression::new(-max - 1, 1, max)?.into())
    }

    /// The primitive type of the values from `min` to `max` in steps of
    /// `stride`.
    ///
    /// Values from zero in steps of one are [`Bits`] when they fill `width`
    /// bits, and otherwise [`Bounded`]. Any other values are a
    /// [`Progression`].
    pub fn from_range(min: i64, max: i64, stride: u32, width: u8) -> Result<Self> {
        if min != 0 || stride != 1 {
            return Ok(Progression::new(min, stride, max)?.into());
        }
        let max = u32::try_from(max)
            .with_context(|| format!("a maximum of {max} for a field of {width} bits"))?;
        if u64::from(max) == bits_max(width)? {
            return Ok(Self::bits(width));
        }
        Ok(Bounded::new(width, max)?.into())
    }
}

impl From<Bounded> for Primitive {
    fn from(bounded: Bounded) -> Self {
        Self::Bounded(bounded)
    }
}

impl From<Progression> for Primitive {
    fn from(progression: Progression) -> Self {
        Self::Progression(progression)
    }
}

/// The largest value `width` bits hold.
fn bits_max(width: u8) -> Result<u64> {
    ensure!(
        width <= 64,
        "a field of {width} bits is wider than the widest word, 64 bits"
    );
    Ok(1u64.unbounded_shl(u32::from(width)).wrapping_sub(1))
}

/// An unconstrained `width`-bit value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bits {
    pub width: u8,
}

/// A `width`-bit value constrained to `0..=max`; values above `max`
/// are architecturally undefined and rejected on decode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Bounded {
    width: u8,
    max: u32,
}

impl Bounded {
    /// The values `0..=max` in a field of `width` bits.
    pub fn new(width: u8, max: u32) -> Result<Self> {
        let full = bits_max(width)?;
        ensure!(
            u64::from(max) < full,
            "a bound of {max} is not below the {full} a field of {width} bits holds"
        );
        Ok(Self { width, max })
    }

    /// The width of the field carrying the value.
    pub fn width(&self) -> u8 {
        self.width
    }

    /// The largest value.
    pub fn max(&self) -> u32 {
        self.max
    }
}

impl<'de> Deserialize<'de> for Bounded {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            width: u8,
            max: u32,
        }

        let Fields { width, max } = Fields::deserialize(deserializer)?;
        Self::new(width, max).map_err(serde::de::Error::custom)
    }
}

/// Values from `min` to `max` in steps of `stride`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Progression {
    min: i64,
    stride: u32,
    max: i64,
}

impl Progression {
    /// The values from `min` to `max` in steps of `stride`.
    pub fn new(min: i64, stride: u32, max: i64) -> Result<Self> {
        ensure!(stride > 0, "a stride has to be above zero");
        ensure!(min <= max, "the minimum {min} is above the maximum {max}");
        ensure!(
            max.abs_diff(min).is_multiple_of(u64::from(stride)),
            "a stride of {stride} does not divide the span from {min} to {max}"
        );

        // Check the set has no other shape.
        ensure!(
            min < max || stride == 1,
            "a single value has no stride, so not {stride}"
        );
        ensure!(
            min != 0 || stride != 1,
            "the values from zero in steps of one are a field's own, up to {max}"
        );
        Ok(Self { min, stride, max })
    }

    /// The smallest value.
    pub fn min(&self) -> i64 {
        self.min
    }

    /// The spacing between consecutive values.
    pub fn stride(&self) -> u32 {
        self.stride
    }

    /// The largest value.
    pub fn max(&self) -> i64 {
        self.max
    }
}

impl<'de> Deserialize<'de> for Progression {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            min: i64,
            stride: u32,
            max: i64,
        }

        let Fields { min, stride, max } = Fields::deserialize(deserializer)?;
        Self::new(min, stride, max).map_err(serde::de::Error::custom)
    }
}

/// A guarded partition tree mapping an instruction word to its entry.
///
/// Each [`Node`] routes on bit-slices to a [`Child`]; a [`Child::Leaf`]
/// names an [`Entry`]. The tree is pruned to the supported encodings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecodeTree {
    pub root: Node,
}

/// A discriminating vertex: route on shared discriminators to a child.
///
/// A word takes the first edge whose patterns it matches. Edges need not
/// be exhaustive; unmatched input is unsupported. The root has no
/// enclosing region and so no name; named regions are reached through a
/// [`Child::Region`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    /// The discriminators tested, shared by every edge.
    pub fields: Vec<Discriminator>,
    pub edges: Vec<Edge>,
}

impl Node {
    /// The child every word reaches.
    ///
    /// `None` unless the node tests no field and has one edge.
    pub fn unconditional_child(&self) -> Option<&Child> {
        match self.edges.as_slice() {
            [edge] if self.fields.is_empty() => Some(&edge.child),
            _ => None,
        }
    }

    /// The leaves reached through this node.
    pub fn leaves(&self) -> Vec<&Leaf> {
        self.edges
            .iter()
            .flat_map(|edge| edge.child.leaves())
            .collect()
    }
}

/// One route out of a [`Node`]: a per-discriminator guard and the child
/// it selects.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    /// One pattern per [`Node`] discriminator, in order.
    pub patterns: Vec<BitPattern>,
    pub child: Child,
}

/// What an [`Edge`] reaches: a named sub-region, a terminal encoding,
/// or an unallocated region.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Child {
    Region(Region),
    Leaf(Leaf),
    /// An architecturally unallocated region: the input is UNDEF.
    Unallocated,
}

impl Child {
    /// The leaves reached through this child.
    pub fn leaves(&self) -> Vec<&Leaf> {
        match self {
            Child::Region(region) => region.node.leaves(),
            Child::Leaf(leaf) => vec![leaf],
            Child::Unallocated => Vec::new(),
        }
    }
}

/// A named region of the encoding space, such as `dpimm` or `log_imm`:
/// descend into its node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Region {
    pub name: String,
    pub node: Node,
}

/// A terminal: the input decodes to this [`Entry`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Leaf {
    pub entry: String,
}

/// A named bit-field a node routes on, positioned by its
/// least-significant bit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Discriminator {
    /// The field tested, e.g. `op0` or `sf`.
    pub name: String,
    pub lsb: u8,
    pub width: u8,
}

impl Discriminator {
    /// The bits `pattern` fixes when tested at this discriminator.
    ///
    /// In word position, as [`Encoding::fixed`] gives an encoding's.
    pub fn footprint(&self, pattern: &BitPattern) -> Result<Fixed> {
        ensure!(
            pattern.width() == self.width,
            "pattern `{pattern}` does not fit the {}-bit discriminator `{}`",
            self.width,
            self.name,
        );
        Fixed::placed(pattern, self.lsb)
    }
}

/// The assembly syntax of a module's entries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Syntax {
    pub register_files: Vec<RegisterFile>,
    pub templates: Vec<Template>,
}

/// An entry's assembly template.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Template {
    /// The entry's name.
    pub name: String,
    pub terms: Vec<Term>,
}

impl Template {
    /// One placeholder for each field of the template.
    ///
    /// A field may occur more than once, as `CNT_asimdmisc_R`'s `t` after both
    /// registers. Every occurrence must be spelled the same.
    pub fn placeholders(&self) -> Result<Vec<&Placeholder>> {
        let mut placeholders: Vec<&Placeholder> = Vec::new();
        for placeholder in self.terms.iter().flat_map(Term::placeholders) {
            match placeholders
                .iter()
                .find(|first| first.field == placeholder.field)
            {
                Some(first) if *first == placeholder => {}
                Some(_) => bail!(
                    "field `{}` occurs twice, spelled differently",
                    placeholder.field
                ),
                None => placeholders.push(placeholder),
            }
        }
        Ok(placeholders)
    }

    /// The names of the register files the template's placeholders use.
    pub fn register_file_names(&self) -> Vec<&str> {
        let mut names = Vec::new();
        for placeholder in self.terms.iter().flat_map(Term::placeholders) {
            if let Spelling::Register(register) = &placeholder.spelling {
                names.extend(register.file.file_names());
            }
        }
        names
    }
}

/// A term of an assembly template.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Term {
    Text(Text),
    Placeholder(Placeholder),
    Optional(Optional),
}

impl Term {
    fn placeholders(&self) -> Vec<&Placeholder> {
        match self {
            Self::Text(_) => Vec::new(),
            Self::Placeholder(placeholder) => vec![placeholder],
            Self::Optional(optional) => {
                optional.terms.iter().flat_map(Self::placeholders).collect()
            }
        }
    }
}

/// Literal text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    pub text: String,
}

/// A group of terms the template marks optional.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Optional {
    pub terms: Vec<Term>,
}

/// A placeholder for an IR field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placeholder {
    /// The symbol the placeholder names, such as AArch64's `Xd|SP`.
    pub symbol: String,
    /// The IR field the placeholder prints.
    pub field: String,
    pub spelling: Spelling,
}

/// How a placeholder's field is spelled.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Spelling {
    /// A register.
    Register(RegisterSpelling),
    /// An enum variant.
    Table(SpellingTable),
    /// The value itself.
    Value,
}

/// The spelling of a register.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegisterSpelling {
    pub file: FileChoice,
}

/// The choice of a register's file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum FileChoice {
    /// One file for every value, such as AArch64's `x`.
    Fixed(FixedFile),
    /// A file for each variant of another field, such as AArch64's extend.
    Table(FileTable),
    /// A file for each value of one bit of a bits field, such as
    /// AArch64's `TBZ`, whose bit number's bit 5 chooses `w` or `x`.
    Bit(FileBit),
}

impl FileChoice {
    /// The names of the register files the choice can make.
    pub fn file_names(&self) -> Vec<&str> {
        match self {
            Self::Fixed(fixed) => vec![fixed.file.as_str()],
            Self::Table(table) => table.rows.iter().map(|row| row.file.as_str()).collect(),
            Self::Bit(bit) => vec![bit.clear.as_str(), bit.set.as_str()],
        }
    }
}

/// The one register file for every value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixedFile {
    /// The name of the register file.
    pub file: String,
}

/// How the registers of an IR type are written in assembly, such as
/// AArch64's `Gpr` as `x0` to `x30` and `xzr`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegisterFile {
    /// The name a placeholder refers to the register file by.
    pub name: String,
    /// The IR type of the register file's registers.
    pub ty: String,
    /// The type's field that holds the register's index.
    pub index: String,
    /// Written before the index, as `r` in BPF's `r3`.
    pub prefix: String,
    /// Indices written by name instead.
    pub names: Vec<RegisterName>,
}

/// An index written by name, such as AArch64's 31 as `sp`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegisterName {
    pub index: u8,
    pub name: String,
}

/// The register file for each variant of an enum field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileTable {
    /// The IR field that chooses the file.
    pub field: String,
    pub rows: Vec<FileRow>,
}

/// One variant's register file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileRow {
    pub variant: String,
    /// The name of the register file.
    pub file: String,
}

/// The register file for each value of one bit of a bits field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileBit {
    /// The IR field whose bit chooses the file.
    pub field: String,
    /// The bit's position in the field's value.
    pub bit: u8,
    /// The name of the register file when the bit is 0.
    pub clear: String,
    /// The name of the register file when the bit is 1.
    pub set: String,
}

/// The spelling of an enum's variants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpellingTable {
    pub rows: Vec<SpellingRow>,
}

/// One variant's text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpellingRow {
    pub variant: String,
    pub text: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bit_pattern_range() {
        let cases = [
            ("011", Some(3..=3)),
            ("11xxx", Some(24..=31)),
            ("xxx", Some(0..=7)),
            ("x1x", None),
        ];
        for (pattern, range) in cases {
            let parsed: BitPattern = pattern.parse().unwrap();
            assert_eq!(parsed.range(), range, "{pattern}");
        }
        assert_eq!(BitPattern::any(64).unwrap().range(), Some(0..=u64::MAX));
    }
}
