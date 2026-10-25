use std::fmt;

use anyhow::{Result, bail};
use serde::{Deserialize, Deserializer, Serialize, de};
use strum::{Display, EnumString, VariantArray};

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

    /// The other end.
    #[must_use]
    pub fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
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
    /// The direction that reads `side`.
    pub fn reading(side: Side) -> Self {
        match side {
            Side::Left => Self::Forward,
            Side::Right => Self::Backward,
        }
    }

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
    /// An integer narrowed by a static predicate.
    Refined(Refined),
    Named(Ident),
    Tuple(Vec<Type>),
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int(int) => write!(f, "{int}"),
            Self::Refined(refined) => write!(f, "{refined}"),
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

/// An integer refined to the values of an arithmetic progression.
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
        if refinement.min < backing.smallest() || refinement.largest() > backing.largest() {
            bail!("{refinement} does not fit {backing}");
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
        let Progression {
            min,
            stride,
            last_index,
        } = self.refinement;
        if let Some(width) = self.as_bits_width() {
            return IntKind::Bits(width);
        }
        if self.backing.is_signed() && self.refinement.is_twos_complement() {
            return IntKind::Signed { stride, last_index };
        }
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
        let n = self.refinement.as_bits_width()?;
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
            IntKind::Scaled { .. }
            | IntKind::Offset { .. }
            | IntKind::Affine { .. }
            | IntKind::Signed { .. } => write!(f, "{}({})", self.backing, self.refinement),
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
    /// Bounded integer: `0..=max`
    Bounded(u32),
    /// Scaled integer: `0..=stride*last_index` in steps of `stride`.
    Scaled { stride: u32, last_index: u32 },
    /// Offset integer: `min..=min+last_index` in steps of one.
    Offset { min: i64, last_index: u32 },
    /// Affine integer: `min..=min+stride*last_index` in steps of `stride`.
    Affine {
        min: i64,
        stride: u32,
        last_index: u32,
    },
    /// Signed integer: `-2^(n-1)..=2^(n-1)-1` times `stride`, where
    /// `last_index` is `2^n-1`.
    Signed { stride: u32, last_index: u32 },
}

/// The raw integer type carrying a refined one.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Display, EnumString, VariantArray,
)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum BackingType {
    U8,
    U16,
    U32,
    I8,
    I16,
    I32,
    I64,
}

impl BackingType {
    /// How many bits it holds.
    pub fn bits(self) -> u8 {
        match self {
            Self::U8 | Self::I8 => 8,
            Self::U16 | Self::I16 => 16,
            Self::U32 | Self::I32 => 32,
            Self::I64 => 64,
        }
    }

    /// Reports whether it holds values below zero.
    pub fn is_signed(self) -> bool {
        match self {
            Self::U8 | Self::U16 | Self::U32 => false,
            Self::I8 | Self::I16 | Self::I32 | Self::I64 => true,
        }
    }

    /// The smallest value it holds.
    pub fn smallest(self) -> i64 {
        match self {
            Self::U8 | Self::U16 | Self::U32 => 0,
            Self::I8 => i64::from(i8::MIN),
            Self::I16 => i64::from(i16::MIN),
            Self::I32 => i64::from(i32::MIN),
            Self::I64 => i64::MIN,
        }
    }

    /// The largest value it holds.
    pub fn largest(self) -> i128 {
        match self {
            Self::U8 => i128::from(u8::MAX),
            Self::U16 => i128::from(u16::MAX),
            Self::U32 => i128::from(u32::MAX),
            Self::I8 => i128::from(i8::MAX),
            Self::I16 => i128::from(i16::MAX),
            Self::I32 => i128::from(i32::MAX),
            Self::I64 => i128::from(i64::MAX),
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
        Self::for_range(0, value.into()).expect("`U32` holds every `u32`")
    }

    /// The narrowest backing type holding every value from `min` to `max`.
    ///
    /// Of two the same width, the unsigned one is taken, so it is signed
    /// exactly when `min` is below zero.
    pub fn for_range(min: i64, max: i64) -> Result<Self> {
        let Some(backing) = Self::VARIANTS
            .iter()
            .copied()
            .filter(|backing| backing.smallest() <= min && i128::from(max) <= backing.largest())
            .min_by_key(|backing| (backing.bits(), backing.is_signed()))
        else {
            bail!("no backing type holds {min} to {max}");
        };
        Ok(backing)
    }
}

/// An arithmetic progression.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progression {
    pub min: i64,
    pub stride: u32,
    pub last_index: u32,
}

impl Progression {
    /// The arithmetic progression of values between `min` and `max` separated
    /// by `stride`.
    pub fn from_range(min: i64, max: i64, stride: u32) -> Result<Self> {
        if min > max {
            bail!("the minimum {min} is above the maximum {max}");
        }
        let span = max.abs_diff(min);
        let Some(count) = span.checked_div(u64::from(stride)) else {
            bail!("a stride of zero steps nowhere");
        };
        if !span.is_multiple_of(u64::from(stride)) {
            bail!("a stride of {stride} does not divide the span from {min} to {max}");
        }
        let Ok(last_index) = u32::try_from(count) else {
            bail!("the span from {min} to {max} has too many steps of {stride} to count");
        };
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
    pub fn largest(self) -> i128 {
        i128::from(self.min) + i128::from(self.stride) * i128::from(self.last_index)
    }

    /// Reports whether these are the values of a two's complement field,
    /// times the stride.
    ///
    /// A field of `n` bits holds `2^n` of them, from `-2^(n-1)` to
    /// `2^(n-1) - 1`.
    pub fn is_twos_complement(self) -> bool {
        let count = u64::from(self.last_index) + 1;
        let half = i128::from(count / 2);
        count.is_power_of_two()
            && count > 1
            && i128::from(self.min) == -i128::from(self.stride) * half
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
        if self.min % i64::from(k) != 0 || !self.stride.is_multiple_of(k) {
            bail!("{k} does not divide every value of {self}");
        }
        Ok(Self {
            min: self.min / i64::from(k),
            stride: self.stride / k,
            last_index: self.last_index,
        })
    }

    /// Every value less `m`.
    pub fn subtract(self, m: u32) -> Result<Self> {
        let Some(min) = self.min.checked_sub(i64::from(m)) else {
            bail!("{self} less {m} is too small to represent");
        };
        Ok(Self { min, ..self })
    }

    /// Every value times `k`.
    pub fn multiply(self, k: u32) -> Result<Self> {
        if k == 0 {
            bail!("multiplying by zero");
        }
        let (Some(min), Some(stride)) = (
            self.min.checked_mul(i64::from(k)),
            self.stride.checked_mul(k),
        ) else {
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
        let Some(min) = self.min.checked_add(i64::from(m)) else {
            bail!("{self} plus {m} is too large to represent");
        };
        Ok(Self { min, ..self })
    }

    /// Every value of a whole field, cast to signed.
    ///
    /// A field of `n` bits holds `0..2^n-1`, which cast to signed are
    /// `-2^(n-1)..2^(n-1)-1`.
    pub fn cast_signed(self) -> Result<Self> {
        if self.as_bits_width().is_none() {
            bail!(
                "{} casts a whole field, and {self} is not one",
                Cast::Signed
            );
        }
        Ok(Self {
            min: -(i64::from(self.last_index) + 1) / 2,
            ..self
        })
    }

    /// The values of two whole fields concatenated, most significant first.
    ///
    /// Fields of `n` and `m` bits concatenate to one of `n + m` bits.
    pub fn concat(parts: &[Self]) -> Result<Self> {
        let [high, low] = parts else {
            bail!("{} concatenates exactly two fields", Operation::Concat);
        };
        let mut width = 0;
        for part in [high, low] {
            let Some(n) = part.as_bits_width() else {
                bail!(
                    "{part} is not a whole field for {} to concatenate",
                    Operation::Concat
                );
            };
            if n == 0 {
                bail!(
                    "{} concatenates fields of one bit or more",
                    Operation::Concat
                );
            }
            width += u32::from(n);
        }
        if width > 32 {
            bail!("the concatenation's {width} bits exceed the thirty-two an integer holds");
        }
        Ok(Self::bounded(u32::MAX >> (32 - width)))
    }

    /// The `n` of `bits(n)`, where these are its values: `0..2^n-1`.
    fn as_bits_width(self) -> Option<u8> {
        let count = u64::from(self.last_index) + 1;
        if self.min != 0 || self.stride != 1 || !count.is_power_of_two() {
            return None;
        }
        u8::try_from(count.trailing_zeros()).ok()
    }
}

/// The values an operation applies to, or gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Values {
    /// One integer's: `0..63 by 1`.
    Int(Progression),
    /// Each field's, for a tuple of them.
    Tuple(Vec<Progression>),
}

impl Values {
    /// These values after `op`.
    pub fn apply(self, op: Operation) -> Result<Self> {
        let values = match (op, self) {
            (Operation::Divide(k), Self::Int(values)) => values.divide(k),
            (Operation::Subtract(m), Self::Int(values)) => values.subtract(m),
            (Operation::Multiply(k), Self::Int(values)) => values.multiply(k),
            (Operation::Offset(m), Self::Int(values)) => values.offset(m),
            (Operation::Cast(Cast::Signed), Self::Int(values)) => values.cast_signed(),
            (Operation::Concat, Self::Tuple(parts)) => Progression::concat(&parts),
            (Operation::Concat, Self::Int(values)) => {
                bail!("{op} concatenates a tuple of fields rather than the integer {values}")
            }
            (
                Operation::Divide(_)
                | Operation::Subtract(_)
                | Operation::Multiply(_)
                | Operation::Offset(_)
                | Operation::Cast(_),
                Self::Tuple(_),
            ) => bail!("{op} applies to one integer rather than a tuple"),
        }?;
        Ok(Self::Int(values))
    }
}

impl fmt::Display for Progression {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}..{} by {}", self.min, self.largest(), self.stride)
    }
}

/// An integer type narrowed by a static predicate: `bits(3) where != 0b011`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refined {
    pub base: Int,
    pub predicate: Predicate,
}

impl fmt::Display for Refined {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} where {}",
            self.base,
            self.predicate.spell(&self.base, Precedence::Any)
        )
    }
}

/// A static predicate on an integer's value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Predicate {
    /// The value compared with a constant: `!= 0b011`.
    Compare(Comparison, i64),
    /// The predicate does not hold: `!(== 0)`.
    Not(Box<Predicate>),
    /// Both predicates hold: `> 0 && != 3`.
    And(Box<Predicate>, Box<Predicate>),
    /// Either predicate holds: `< 3 || > 5`.
    Or(Box<Predicate>, Box<Predicate>),
}

impl Predicate {
    /// The predicate as the source writes it on values of `base`, in
    /// parentheses where it binds more loosely than `context`.
    fn spell(&self, base: &Int, context: Precedence) -> String {
        let spelled = match self {
            Self::Compare(comparison, v) => {
                // At a `bits(n)` base, the constant prints as a bits literal
                // of that width.
                if let (IntKind::Bits(width), Ok(bits)) = (base.kind(), u32::try_from(*v)) {
                    format!("{comparison} 0b{bits:0width$b}", width = usize::from(width))
                } else {
                    format!("{comparison} {v}")
                }
            }
            Self::Not(p) => format!("!({})", p.spell(base, Precedence::Any)),
            Self::And(p, q) => format!(
                "{} && {}",
                p.spell(base, Precedence::And),
                q.spell(base, Precedence::Operand)
            ),
            Self::Or(p, q) => format!(
                "{} || {}",
                p.spell(base, Precedence::Or),
                q.spell(base, Precedence::And)
            ),
        };
        if self.precedence() < context {
            return format!("({spelled})");
        }
        spelled
    }

    /// How tightly the source binds it.
    fn precedence(&self) -> Precedence {
        match self {
            Self::Compare(..) | Self::Not(_) => Precedence::Operand,
            Self::And(..) => Precedence::And,
            Self::Or(..) => Precedence::Or,
        }
    }
}

/// How tightly the source binds a predicate, loosest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Precedence {
    /// Where no predicate needs parentheses.
    Any,
    Or,
    And,
    /// A comparison or a negation.
    Operand,
}

/// How a predicate compares the value with a constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Comparison {
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}

impl fmt::Display for Comparison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Equal => "==",
            Self::NotEqual => "!=",
            Self::Less => "<",
            Self::LessOrEqual => "<=",
            Self::Greater => ">",
            Self::GreaterOrEqual => ">=",
        })
    }
}

/// What a call runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Callee {
    /// A mapping the program declares.
    Mapping(Ident),
    /// The map a clause's arithmetic denotes.
    Arith(ArithMap),
}

impl fmt::Display for Callee {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mapping(name) => write!(f, "{name}"),
            Self::Arith(map) => write!(f, "{map}"),
        }
    }
}

/// The map a clause's arithmetic denotes.
///
/// Its operations take the argument's values to the result's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArithMap {
    /// What the operations apply to: an integer, or a tuple of them.
    pub argument: Argument,
    /// The operations, innermost first.
    pub ops: Vec<Operation>,
    /// The integer they give, at the position it fills.
    pub result: Int,
}

impl ArithMap {
    /// The argument with the operations applied, written as the source writes
    /// them: `sint(bits(7)) * 8`.
    pub fn argument_expression(&self) -> String {
        let mut spelled = self.argument.to_string();
        // The fields `spelled` is a tuple of, until an operation applies.
        let mut fields = match &self.argument {
            Argument::Tuple(ints) => Some(ints),
            Argument::Int(_) => None,
        };
        // Whether `spelled` is written with an operator, so another takes
        // parentheses.
        let mut operator = false;
        for op in &self.ops {
            spelled = match (op.fixity(), fields.take()) {
                (Fixity::Infix, Some(ints)) => ints
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(&format!(" {op} ")),
                (Fixity::Prefix | Fixity::Infix, _) => format!("{op}({spelled})"),
                (Fixity::Postfix, _) if operator => format!("({spelled}) {op}"),
                (Fixity::Postfix, _) => format!("{spelled} {op}"),
            };
            operator = op.fixity().is_operator();
        }
        spelled
    }
}

impl fmt::Display for ArithMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({} <-> {})", self.argument_expression(), self.result)
    }
}

/// What an arithmetic map's operations apply to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Argument {
    /// An integer: `pimm` in `pimm / 8`.
    Int(Int),
    /// A tuple of them: `immhi` and `immlo` in `immhi ++ immlo`.
    Tuple(Vec<Int>),
}

impl Argument {
    /// The values the operations start from.
    pub fn values(&self) -> Values {
        match self {
            Self::Int(int) => Values::Int(int.refinement()),
            Self::Tuple(ints) => Values::Tuple(ints.iter().copied().map(Int::refinement).collect()),
        }
    }
}

impl fmt::Display for Argument {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int(int) => write!(f, "{int}"),
            Self::Tuple(ints) => {
                write!(f, "(")?;
                for (i, int) in ints.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{int}")?;
                }
                write!(f, ")")
            }
        }
    }
}

/// One operation of an arithmetic map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Operation {
    /// Every value divided by a constant: `/ 8`.
    Divide(u32),
    /// Every value less a constant: `- 1024`.
    Subtract(u32),
    /// Every value times a constant: `* 8`.
    Multiply(u32),
    /// Every value offset by a constant: `+ 1024`.
    Offset(u32),
    /// Every value cast: `sint(imm9)`.
    Cast(Cast),
    /// Whole fields concatenated, most significant first: `immhi ++ immlo`.
    Concat,
}

impl Operation {
    /// Reports whether it keeps the values in their order.
    pub fn preserves_order(&self) -> bool {
        match self {
            Self::Divide(_) | Self::Subtract(_) | Self::Multiply(_) | Self::Offset(_) => true,
            Self::Cast(_) | Self::Concat => false,
        }
    }

    /// Where the source writes it, relative to what it applies to.
    pub fn fixity(&self) -> Fixity {
        match self {
            Self::Divide(_) | Self::Subtract(_) | Self::Multiply(_) | Self::Offset(_) => {
                Fixity::Postfix
            }
            Self::Cast(_) => Fixity::Prefix,
            Self::Concat => Fixity::Infix,
        }
    }
}

impl fmt::Display for Operation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Divide(k) => write!(f, "/ {k}"),
            Self::Subtract(m) => write!(f, "- {m}"),
            Self::Multiply(k) => write!(f, "* {k}"),
            Self::Offset(m) => write!(f, "+ {m}"),
            Self::Cast(cast) => write!(f, "{cast}"),
            Self::Concat => write!(f, "++"),
        }
    }
}

/// Where the source writes a map, relative to what it applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fixity {
    /// Before it, as a call: `encdec_gpr(xd)`, `sint(imm9)`.
    Prefix,
    /// After it: `pimm / 8`.
    Postfix,
    /// Between the fields of the tuple it applies to: `immhi ++ immlo`.
    Infix,
}

impl Fixity {
    /// Reports whether the source writes the map as an operator rather than a
    /// call: `pimm / 8`, `immhi ++ immlo`.
    pub fn is_operator(self) -> bool {
        match self {
            Self::Prefix => false,
            Self::Postfix | Self::Infix => true,
        }
    }
}

/// A cast an arithmetic map applies, spelled as the call that applies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Display, EnumString)]
#[serde(rename_all = "snake_case")]
pub enum Cast {
    /// To the signed integer of the field's width: `sint(imm9)`.
    #[strum(serialize = "sint")]
    Signed,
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
    fn int(backing: BackingType, min: i64, max: i64, stride: u32) -> Int {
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
        assert_eq!(
            int(BackingType::I16, -512, 504, 8).to_string(),
            "i16(-512..504 by 8)",
        );
        assert_eq!(
            int(BackingType::I64, -4294967296, 4294963200, 4096).to_string(),
            "i64(-4294967296..4294963200 by 4096)",
        );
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
    fn test_classifies_signed() {
        // Only the values of a two's complement field times a stride are
        // `Signed`; any other signed integer takes the shape of its minimum
        // and stride.
        assert_eq!(
            int(BackingType::I16, -512, 504, 8).kind(),
            IntKind::Signed {
                stride: 8,
                last_index: 127,
            },
        );
        assert_eq!(
            int(BackingType::I64, -4294967296, 4294963200, 4096).kind(),
            IntKind::Signed {
                stride: 4096,
                last_index: 2097151,
            },
        );
        assert_eq!(
            int(BackingType::I16, -255, 256, 1).kind(),
            IntKind::Offset {
                min: -255,
                last_index: 511,
            },
        );
        assert_eq!(
            int(BackingType::I16, -6, 5, 1).kind(),
            IntKind::Offset {
                min: -6,
                last_index: 11,
            },
        );
        assert_eq!(
            int(BackingType::I16, -4, 8, 4).kind(),
            IntKind::Affine {
                min: -4,
                stride: 4,
                last_index: 3,
            },
        );
    }

    #[test]
    fn test_casts_signed() {
        let field = Progression::bounded(127);
        let offsets = Progression::from_range(-512, 504, 8).unwrap();
        let scaled = Progression::from_range(0, 32760, 8).unwrap();

        assert_eq!(field.cast_signed().unwrap(), offsets.divide(8).unwrap());
        assert_eq!(
            scaled.cast_signed().unwrap_err().to_string(),
            "sint casts a whole field, and 0..32760 by 8 is not one",
        );
    }

    #[test]
    fn test_rejects_negative_unsigned() {
        let refinement = Progression::from_range(-4, 3, 1).unwrap();

        let err = Int::new(BackingType::U8, refinement).unwrap_err();

        assert_eq!(err.to_string(), "-4..3 by 1 does not fit u8");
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

    /// The value compared with `v`.
    fn compare(comparison: Comparison, v: i64) -> Predicate {
        Predicate::Compare(comparison, v)
    }

    /// Both `p` and `q`.
    fn and(p: Predicate, q: Predicate) -> Predicate {
        Predicate::And(Box::new(p), Box::new(q))
    }

    /// Either `p` or `q`.
    fn or(p: Predicate, q: Predicate) -> Predicate {
        Predicate::Or(Box::new(p), Box::new(q))
    }

    /// `base` narrowed by `predicate`, as the source writes it.
    fn refined(base: &Int, predicate: Predicate) -> String {
        Refined {
            base: *base,
            predicate,
        }
        .to_string()
    }

    #[test]
    fn test_prints_refined() {
        let bits = Int::bits(3).unwrap();
        let bounded = int(BackingType::U8, 0, 9, 1);

        assert_eq!(
            refined(&bits, compare(Comparison::NotEqual, 3)),
            "bits(3) where != 0b011",
        );
        assert_eq!(
            refined(&bits, compare(Comparison::NotEqual, -1)),
            "bits(3) where != -1",
        );
        assert_eq!(
            refined(
                &bounded,
                and(
                    compare(Comparison::GreaterOrEqual, 2),
                    compare(Comparison::LessOrEqual, 7),
                ),
            ),
            "u8(9) where >= 2 && <= 7",
        );
    }

    #[test]
    fn test_prints_refined_parentheses() {
        let bits = Int::bits(3).unwrap();
        let either = or(
            compare(Comparison::Less, 1),
            compare(Comparison::Greater, 5),
        );

        assert_eq!(
            refined(&bits, and(either.clone(), compare(Comparison::NotEqual, 3)),),
            "bits(3) where (< 0b001 || > 0b101) && != 0b011",
        );
        assert_eq!(
            refined(&bits, or(compare(Comparison::Equal, 3), either)),
            "bits(3) where == 0b011 || (< 0b001 || > 0b101)",
        );
        assert_eq!(
            refined(
                &bits,
                Predicate::Not(Box::new(compare(Comparison::Equal, 3)))
            ),
            "bits(3) where !(== 0b011)",
        );
    }
}
