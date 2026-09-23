use std::fmt;

use anyhow::{Result, bail};
use serde::{Deserialize, Deserializer, Serialize, de};

use crate::source::Ident;

/// A `T` at each end of a mapping.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ends<T> {
    pub left: T,
    pub right: T,
}

impl<T> Ends<T> {
    pub fn on(&self, side: Side) -> &T {
        match side {
            Side::Left => &self.left,
            Side::Right => &self.right,
        }
    }

    /// The end `dir` reads.
    pub fn read_by(&self, dir: Dir) -> &T {
        self.on(dir.input())
    }

    /// The end `dir` builds.
    pub fn built_by(&self, dir: Dir) -> &T {
        self.on(dir.output())
    }
}

/// Which end of a mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    /// Both ends, left first.
    pub fn both() -> [Self; 2] {
        [Self::Left, Self::Right]
    }

    /// What `dir` does with this end.
    pub fn mode(self, dir: Dir) -> Mode {
        if self == dir.input() {
            Mode::Read
        } else {
            Mode::Build
        }
    }
}

impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Left => "left",
            Self::Right => "right",
        })
    }
}

/// Direction of mapping execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dir {
    Forward,
    Backward,
}

impl Dir {
    /// The end this direction reads.
    pub fn input(self) -> Side {
        match self {
            Self::Forward => Side::Left,
            Self::Backward => Side::Right,
        }
    }

    /// The end this direction builds.
    pub fn output(self) -> Side {
        match self {
            Self::Forward => Side::Right,
            Self::Backward => Side::Left,
        }
    }

    /// The other direction.
    #[must_use]
    pub fn other(self) -> Self {
        match self {
            Self::Forward => Self::Backward,
            Self::Backward => Self::Forward,
        }
    }

    /// The name `mapping` takes as a function running in this direction.
    pub fn function_name(self, mapping: &Ident) -> Ident {
        Ident::new(
            format!("{mapping}_{dir}", dir = self.abbrev()),
            mapping.pos(),
        )
    }

    /// Short name for the direction.
    pub fn abbrev(&self) -> &'static str {
        match self {
            Self::Forward => "fwd",
            Self::Backward => "back",
        }
    }
}

/// What a direction does with one end of a clause.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Read,
    Build,
}

impl Mode {
    /// The direction a callee runs in this mode.
    pub fn dir(self) -> Dir {
        match self {
            Self::Read => Dir::Backward,
            Self::Build => Dir::Forward,
        }
    }
}

/// Type representation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Type {
    Int(Int),
    Named(Ident),
    Tuple(Vec<Type>),
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int(int) => write!(f, "{int}"),
            Self::Named(name) => write!(f, "{name}"),
            Self::Tuple(elems) => {
                write!(f, "(")?;
                for (i, elem) in elems.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{elem}")?;
                }
                write!(f, ")")
            }
        }
    }
}

/// An unsigned integer refined to the values of an arithmetic progression.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Int {
    backing: BackingType,
    refinement: Progression,
}

impl Int {
    /// The integer held in `backing` and refined to `refinement`.
    pub fn new(backing: BackingType, refinement: Progression) -> Result<Self> {
        if refinement.stride == 0 {
            bail!("a stride of zero steps nowhere");
        }
        if refinement.largest() > backing.largest() {
            bail!("{refinement} does not fit {backing}");
        }
        // `prim` relates an integer to its index for eight- and sixteen-bit
        // values only, so a wider one has nothing but its bound.
        if backing == BackingType::U32 && (refinement.min != 0 || refinement.stride != 1) {
            bail!(
                "{backing} carries only a refinement counting from zero by one, and {refinement} does not"
            );
        }
        Ok(Self {
            backing,
            refinement,
        })
    }

    /// Integer type holding exactly `n` bits.
    pub fn bits(n: u8) -> Result<Self> {
        let backing = BackingType::for_bits(n)?;
        let max = u32::try_from((1u64 << n) - 1).expect("a width of at most thirty-two bits");
        Self::bounded(backing, max)
    }

    /// Integer type admitting the values `0..=max`.
    pub fn bounded(backing: BackingType, max: u32) -> Result<Self> {
        Self::new(backing, Progression::bounded(max))
    }

    /// The raw integer type carrying it.
    pub fn backing(self) -> BackingType {
        self.backing
    }

    /// The progression it is refined to.
    pub fn refinement(self) -> Progression {
        self.refinement
    }

    /// Classifies the integer refinement into a common shape.
    pub fn kind(self) -> IntKind {
        if let Some(width) = self.as_bits_width() {
            return IntKind::Bits(width);
        }
        let Progression {
            min,
            stride,
            last_index,
        } = self.refinement;
        match (min, stride) {
            (0, 1) => IntKind::Bounded(last_index),
            (0, _) => IntKind::Scaled { stride, last_index },
            (_, 1) => IntKind::Offset { min, last_index },
            (_, _) => IntKind::Affine {
                min,
                stride,
                last_index,
            },
        }
    }

    /// Returns the bit width `n` if this refinement takes the `bits(n)` form.
    fn as_bits_width(self) -> Option<u8> {
        if self.refinement.min != 0 || self.refinement.stride != 1 {
            return None;
        }
        let count = u64::from(self.refinement.last_index) + 1;
        if !count.is_power_of_two() {
            return None;
        }
        let n = u8::try_from(count.trailing_zeros()).expect("a count of at most 2^32");
        if BackingType::for_bits(n).ok() != Some(self.backing) {
            return None;
        }
        Some(n)
    }
}

impl fmt::Display for Int {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind() {
            IntKind::Bits(width) => write!(f, "bits({width})"),
            IntKind::Bounded(max) => write!(f, "{}({max})", self.backing),
            IntKind::Scaled { .. } | IntKind::Offset { .. } | IntKind::Affine { .. } => {
                write!(f, "{}({})", self.backing, self.refinement)
            }
        }
    }
}

impl<'de> Deserialize<'de> for Int {
    /// Deserialize via the constructor to validate the integer type.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Fields {
            backing: BackingType,
            refinement: Progression,
        }

        let fields = Fields::deserialize(deserializer)?;
        Self::new(fields.backing, fields.refinement).map_err(de::Error::custom)
    }
}

/// Which kind of integer refinement this type represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntKind {
    /// Unsigned integer of the given bit width: `0..=2^n-1`
    Bits(u8),
    /// Bounded unsigned integer: `0..=max`
    Bounded(u32),
    /// Scaled unsigned integer: `0..=stride*last_index` in steps of `stride`.
    Scaled { stride: u32, last_index: u32 },
    /// Offset unsigned integer: `min..=min+last_index` in steps of one.
    Offset { min: u32, last_index: u32 },
    /// Affine unsigned integer: `min..=min+stride*last_index` in steps of
    /// `stride`.
    Affine {
        min: u32,
        stride: u32,
        last_index: u32,
    },
}

/// The raw unsigned integer type carrying a refined one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackingType {
    U8,
    U16,
    U32,
}

impl BackingType {
    /// How many bits it holds.
    pub fn bits(self) -> u8 {
        match self {
            Self::U8 => 8,
            Self::U16 => 16,
            Self::U32 => 32,
        }
    }

    /// The largest value it holds.
    pub fn largest(self) -> u64 {
        match self {
            Self::U8 => u64::from(u8::MAX),
            Self::U16 => u64::from(u16::MAX),
            Self::U32 => u64::from(u32::MAX),
        }
    }

    /// The backing type a field of `n` bits is carried in.
    pub fn for_bits(n: u8) -> Result<Self> {
        match n {
            1..=8 => Ok(Self::U8),
            9..=16 => Ok(Self::U16),
            17..=32 => Ok(Self::U32),
            _ => bail!("a width of {n} bits has no backing type; thirty-two is the widest"),
        }
    }

    /// The narrowest backing type holding `value`.
    pub fn for_value(value: u32) -> Self {
        if u8::try_from(value).is_ok() {
            Self::U8
        } else if u16::try_from(value).is_ok() {
            Self::U16
        } else {
            Self::U32
        }
    }
}

impl fmt::Display for BackingType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "u{}", self.bits())
    }
}

/// An arithmetic progression.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progression {
    pub min: u32,
    pub stride: u32,
    pub last_index: u32,
}

impl Progression {
    /// The arithmetic progression of values between `min` and `max` separated
    /// by `stride`.
    pub fn from_range(min: u32, max: u32, stride: u32) -> Result<Self> {
        let Some(span) = max.checked_sub(min) else {
            bail!("the minimum {min} is above the maximum {max}");
        };
        let Some(last_index) = span.checked_div(stride) else {
            bail!("a stride of zero steps nowhere");
        };
        if !span.is_multiple_of(stride) {
            bail!("a stride of {stride} does not divide the span from {min} to {max}");
        }
        Ok(Self {
            min,
            stride,
            last_index,
        })
    }

    /// The progression of values `0..=max`, separated by one.
    pub fn bounded(max: u32) -> Self {
        Self {
            min: 0,
            stride: 1,
            last_index: max,
        }
    }

    /// The largest value.
    pub fn largest(self) -> u64 {
        u64::from(self.min) + u64::from(self.stride) * u64::from(self.last_index)
    }

    /// The positions of the values, counting from zero.
    #[must_use]
    pub fn indices(&self) -> Self {
        Self::bounded(self.last_index)
    }

    /// Every value divided by `k`.
    ///
    /// The divisor has to divide the minimum and the stride, since a division
    /// that does not is not one-to-one.
    pub fn divide(self, k: u32) -> Result<Self> {
        if k == 0 {
            bail!("dividing by zero");
        }
        if !self.min.is_multiple_of(k) || !self.stride.is_multiple_of(k) {
            bail!("{k} does not divide every value of {self}");
        }
        Ok(Self {
            min: self.min / k,
            stride: self.stride / k,
            last_index: self.last_index,
        })
    }

    /// Every value less `m`.
    pub fn subtract(self, m: u32) -> Result<Self> {
        let Some(min) = self.min.checked_sub(m) else {
            bail!("{m} is above the minimum of {self}");
        };
        Ok(Self { min, ..self })
    }

    /// Every value times `k`.
    pub fn multiply(self, k: u32) -> Result<Self> {
        if k == 0 {
            bail!("multiplying by zero");
        }
        let (Some(min), Some(stride)) = (self.min.checked_mul(k), self.stride.checked_mul(k))
        else {
            bail!("{self} times {k} is too large to represent");
        };
        Ok(Self {
            min,
            stride,
            ..self
        })
    }

    /// Every value offset by `m`.
    pub fn offset(self, m: u32) -> Result<Self> {
        let Some(min) = self.min.checked_add(m) else {
            bail!("{self} plus {m} is too large to represent");
        };
        Ok(Self { min, ..self })
    }
}

impl fmt::Display for Progression {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}..{} by {}", self.min, self.largest(), self.stride)
    }
}

/// What a call runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Callee {
    /// A mapping the program declares.
    Mapping(Ident),
    /// The map between the two integers a clause's arithmetic relates.
    Arith(Ends<Int>),
}

impl fmt::Display for Callee {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mapping(name) => write!(f, "{name}"),
            Self::Arith(ends) => write!(f, "({} <-> {})", ends.left, ends.right),
        }
    }
}

/// Struct field declaration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub name: Ident,
    pub ty: Type,
}

/// Struct type declaration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeclStruct {
    pub name: Ident,
    pub fields: Vec<Field>,
}

impl fmt::Display for DeclStruct {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "struct {} {{", self.name)?;
        if !self.fields.is_empty() {
            writeln!(f)?;
            for field in &self.fields {
                writeln!(f, "    {}: {},", field.name, field.ty)?;
            }
        }
        write!(f, "}}")
    }
}

/// Enum type declaration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeclEnum {
    pub name: Ident,
    pub variants: Vec<Ident>,
}

impl fmt::Display for DeclEnum {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "enum {} {{", self.name)?;
        for variant in &self.variants {
            writeln!(f, "    {variant},")?;
        }
        write!(f, "}}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The integer carried in `backing` admitting `min` to `max` by `stride`.
    fn int(backing: BackingType, min: u32, max: u32, stride: u32) -> Int {
        Int::new(backing, Progression::from_range(min, max, stride).unwrap()).unwrap()
    }

    #[test]
    fn test_counts_values() {
        let scaled = Progression::from_range(0, 32760, 8).unwrap();

        assert_eq!(scaled.last_index, 4095);
        assert_eq!(scaled.largest(), 32760);
    }

    #[test]
    fn test_rejects_inexact_stride() {
        let err = Progression::from_range(0, 32761, 8).unwrap_err();

        assert_eq!(
            err.to_string(),
            "a stride of 8 does not divide the span from 0 to 32761",
        );
    }

    #[test]
    fn test_rejects_empty_and_stepless_ranges() {
        assert_eq!(
            Progression::from_range(8, 4, 1).unwrap_err().to_string(),
            "the minimum 8 is above the maximum 4",
        );
        assert_eq!(
            Progression::from_range(0, 4, 0).unwrap_err().to_string(),
            "a stride of zero steps nowhere",
        );
    }

    #[test]
    fn test_divides_and_subtracts() {
        let scaled = Progression::from_range(0, 32760, 8).unwrap();
        let shifted = Progression::from_range(100, 352, 4).unwrap();

        assert_eq!(scaled.divide(8).unwrap(), Progression::bounded(4095));
        assert_eq!(scaled.indices(), Progression::bounded(4095));
        assert_eq!(
            shifted.subtract(100).unwrap().divide(4).unwrap(),
            Progression::bounded(63),
        );
    }

    #[test]
    fn test_rejects_inexact_arithmetic() {
        let scaled = Progression::from_range(0, 32760, 8).unwrap();

        assert_eq!(
            scaled.divide(3).unwrap_err().to_string(),
            "3 does not divide every value of 0..32760 by 8",
        );
        assert_eq!(
            scaled.subtract(8).unwrap_err().to_string(),
            "8 is above the minimum of 0..32760 by 8",
        );
        assert_eq!(
            scaled.divide(0).unwrap_err().to_string(),
            "dividing by zero"
        );
    }

    #[test]
    fn test_prints_each_spelling() {
        assert_eq!(Int::bits(12).unwrap().to_string(), "bits(12)");
        assert_eq!(int(BackingType::U8, 0, 4, 1).to_string(), "u8(4)");
        assert_eq!(
            int(BackingType::U16, 0, 32760, 8).to_string(),
            "u16(0..32760 by 8)",
        );
        assert_eq!(int(BackingType::U8, 1, 64, 1).to_string(), "u8(1..64 by 1)");
    }

    #[test]
    fn test_prints_wider_carrier() {
        // `u16(255)` and `bits(8)` admit the same values but are carried
        // differently, so only the narrower one has a width spelling.
        assert_eq!(int(BackingType::U16, 0, 255, 1).to_string(), "u16(255)");
        assert_eq!(Int::bits(8).unwrap().to_string(), "bits(8)");
    }

    #[test]
    fn test_classifies_kinds() {
        assert_eq!(Int::bits(5).unwrap().kind(), IntKind::Bits(5));
        assert_eq!(int(BackingType::U8, 0, 4, 1).kind(), IntKind::Bounded(4));
        assert_eq!(
            int(BackingType::U16, 0, 32760, 8).kind(),
            IntKind::Scaled {
                stride: 8,
                last_index: 4095,
            },
        );
        assert_eq!(
            int(BackingType::U8, 1, 64, 1).kind(),
            IntKind::Offset {
                min: 1,
                last_index: 63,
            },
        );
        assert_eq!(
            int(BackingType::U16, 100, 352, 4).kind(),
            IntKind::Affine {
                min: 100,
                stride: 4,
                last_index: 63,
            },
        );
    }

    #[test]
    fn test_validates_on_deserialize() {
        let json = r#"{"backing":"u8","refinement":{"min":0,"stride":1,"last_index":300}}"#;

        let err = serde_json::from_str::<Int>(json).unwrap_err();

        assert!(
            err.to_string().contains("0..300 by 1 does not fit u8"),
            "{err}"
        );
    }
}
