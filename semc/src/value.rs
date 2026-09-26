//! The value representation used by semantics specialization.
//!
//! A value may be only partly known, since an encoding fixes some bits and
//! leaves the rest to the operand. This representation tracks the known and
//! dynamic components of a value.  In particular, the bit-vector value type is
//! a concatenation of segments, each of which is either a known value or an
//! expression of the segment's width.

use anyhow::{Context as _, Result, bail};
use num_bigint::{BigInt, BigUint};
use num_integer::Integer as _;

use crate::ir::{BitRange, Expr, ExprKind, Name, Slice, Ty};
use crate::typing;

/// Whether every bit of a bitvector is clear or every bit is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fill {
    Zeros,
    Ones,
}

/// The value with every bit of a width set.
fn all_ones(width: u32) -> BigUint {
    (BigUint::ONE << width) - BigUint::ONE
}

/// The value held in one segment of a bit-vector, either a known value or
/// expression of the segment's width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SegmentValue {
    /// A known value.
    Bits(BigUint),
    /// An expression, of the segment's width.
    Expr(Expr),
}

impl SegmentValue {
    /// The expression, when this segment is not a known value.
    pub fn as_expr(&self) -> Option<&Expr> {
        match self {
            SegmentValue::Bits(_) => None,
            SegmentValue::Expr(expr) => Some(expr),
        }
    }
}

/// One segment of a bitvector with a fixed width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    width: u32,
    value: SegmentValue,
}

impl Segment {
    /// Bits of a known value, rejecting one that does not fit the width.
    fn bits(value: impl Into<BigUint>, width: u32) -> Result<Self> {
        let value = value.into();
        if value >= BigUint::ONE << width {
            bail!("bitvector literal {value} does not fit {width} bits");
        }
        Ok(Segment {
            width,
            value: SegmentValue::Bits(value),
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn value(&self) -> &SegmentValue {
        &self.value
    }

    /// The bits, when this segment is a known value.
    pub fn as_bits(&self) -> Option<&BigUint> {
        match &self.value {
            SegmentValue::Bits(value) => Some(value),
            SegmentValue::Expr(_) => None,
        }
    }

    /// The variable this segment stands for.
    pub fn as_var(&self) -> Option<&Name> {
        self.value.as_expr()?.as_var()
    }

    /// A segment taken out of this one, which is within it by construction.
    fn slice(&self, range: BitRange) -> Segment {
        if range.offset == 0 && range.width == self.width {
            return self.clone();
        }
        let value = match &self.value {
            SegmentValue::Bits(value) => {
                let mask = (BigUint::ONE << range.width) - BigUint::ONE;
                SegmentValue::Bits((value >> range.offset) & mask)
            }
            SegmentValue::Expr(expr) => SegmentValue::Expr(Expr::new(
                Ty::Bits(range.width),
                ExprKind::Slice(Slice {
                    value: Box::new(expr.clone()),
                    range,
                }),
            )),
        };
        Segment {
            width: range.width,
            value,
        }
    }

    /// The expression this segment denotes.
    fn into_expr(self) -> Result<Expr> {
        match self.value {
            SegmentValue::Bits(value) => Expr::bits(value, self.width),
            SegmentValue::Expr(expr) => Ok(expr),
        }
    }
}

/// A bitvector formed from a list of segments, most significant first.
///
/// The representation satisfies the invariants: no segment is empty, none is
/// itself a concatenation, and no two adjacent segments are both literals. Two
/// bitvectors that mean the same thing therefore compare equal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BitValue {
    segments: Vec<Segment>,
}

impl BitValue {
    /// A bitvector of a known value.
    pub fn literal(value: impl Into<BigUint>, width: u32) -> Result<Self> {
        let mut bits = BitValue::default();
        bits.push(Segment::bits(value, width)?);
        Ok(bits)
    }

    /// A bitvector with every bit clear.
    pub fn zeros(width: u32) -> Self {
        BitValue::literal(BigUint::ZERO, width).expect("zero fits any width")
    }

    /// A bitvector with every bit set.
    pub fn ones(width: u32) -> Self {
        BitValue::literal(all_ones(width), width).expect("all ones fits its own width")
    }

    /// The bitvector an integer denotes at a width, counting modulo it.
    pub fn wrapping(value: &BigInt, width: u32) -> Self {
        let reduced = value.mod_floor(&(BigInt::ONE << width));
        let reduced = BigUint::try_from(reduced).expect("a remainder is not negative");
        BitValue::literal(reduced, width).expect("a remainder fits the width it is taken at")
    }

    /// The bitvector an expression describes, flattened into segments.
    pub fn from_expr(expr: Expr) -> Result<Self> {
        let mut value = BitValue::default();
        value.push_expr(expr)?;
        Ok(value)
    }

    /// Segments joined, most significant first.
    pub fn join(parts: impl IntoIterator<Item = BitValue>) -> Self {
        let mut value = BitValue::default();
        for part in parts {
            for segment in part.segments {
                value.push(segment);
            }
        }
        value
    }

    pub fn width(&self) -> u32 {
        self.segments.iter().map(Segment::width).sum()
    }

    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// The unsigned value, when every segment is a literal.
    pub fn to_uint(&self) -> Option<BigUint> {
        let mut value = BigUint::ZERO;
        for segment in &self.segments {
            value <<= segment.width;
            value |= segment.as_bits()?;
        }
        Some(value)
    }

    /// The two's complement value, when every segment is a literal.
    pub fn to_int(&self) -> Option<BigInt> {
        let width = self.width();
        let top = u64::from(width.checked_sub(1)?);
        let value = BigInt::from(self.to_uint()?);
        // The top bit weighs negative.
        if value.bit(top) {
            return Some(value - (BigInt::ONE << width));
        }
        Some(value)
    }

    /// The value of one bit, counted from the least significant end, when the
    /// segment holding it is a literal.
    ///
    /// Enough to settle a comparison between two part-known values: one pair
    /// of known bits that differ decides it whatever the rest holds.
    pub fn known_bit(&self, index: u32) -> Option<bool> {
        let mut low = 0;
        for segment in self.segments.iter().rev() {
            if index < low + segment.width {
                return Some(segment.as_bits()?.bit(u64::from(index - low)));
            }
            low += segment.width;
        }
        None
    }

    /// The most significant bit, when the segment holding it is a literal.
    pub fn top_bit(&self) -> Option<bool> {
        let top = self.width().checked_sub(1)?;
        self.known_bit(top)
    }

    /// Whether every segment is a literal.
    pub fn is_literal(&self) -> bool {
        self.segments
            .iter()
            .all(|segment| segment.as_bits().is_some())
    }

    /// The fill this holds, when every bit is known and they are alike.
    pub fn fill(&self) -> Option<Fill> {
        let value = self.to_uint()?;
        if value == BigUint::ZERO {
            return Some(Fill::Zeros);
        }
        if value == all_ones(self.width()) {
            return Some(Fill::Ones);
        }
        None
    }

    /// The bitwise complement, when every bit is known.
    pub fn complement(&self) -> Option<BitValue> {
        let width = self.width();
        let value = all_ones(width) ^ self.to_uint()?;
        Some(BitValue::literal(value, width).expect("a complement fits the width it is taken at"))
    }

    /// Whether this and another agree, where the bits both know settle it.
    ///
    /// Two differ as soon as one pair of known bits differs, and agree only
    /// when every pair is known and agrees. A part-known value does not agree
    /// with itself, since two occurrences of `Arbitrary`, or two reads with a
    /// write between them, need not hold the same value. Comparing with `==`
    /// asks the other question, whether two representations are the same.
    pub fn agrees(&self, other: &BitValue) -> Option<bool> {
        if self.width() != other.width() {
            return None;
        }
        let mut certain = true;
        for index in 0..self.width() {
            match (self.known_bit(index), other.known_bit(index)) {
                (Some(left), Some(right)) if left != right => return Some(false),
                (Some(_), Some(_)) => {}
                _ => certain = false,
            }
        }
        if !certain {
            return None;
        }
        Some(true)
    }

    /// Substitute variable segments with the given bits.
    ///
    /// Every segment is a literal afterwards, so [`BitValue::to_uint`] reads
    /// the whole value.
    pub fn substitute(&self, bits: impl Fn(&Name) -> Option<BigUint>) -> Result<BitValue> {
        let mut value = BitValue::default();
        for segment in &self.segments {
            let Some(name) = segment.as_var() else {
                let literal = segment.as_bits().with_context(|| {
                    format!(
                        "a segment of {} bits is neither known bits nor a variable",
                        segment.width
                    )
                })?;
                value.push(Segment::bits(literal.clone(), segment.width)?);
                continue;
            };
            let given = bits(name).with_context(|| format!("no value for {name}"))?;
            value.push(Segment::bits(given, segment.width)?);
        }
        Ok(value)
    }

    /// A run of bits taken out, counted from the least significant end.
    ///
    /// A range that lines up with one segment gives that segment back
    /// unchanged; one that crosses a boundary splits the segments it spans.
    pub fn slice(&self, range: BitRange) -> Result<BitValue> {
        let end = range.end().with_context(|| {
            format!(
                "slice of {} bits at {} overflows",
                range.width, range.offset
            )
        })?;
        if end > self.width() {
            bail!(
                "slice of {} bits at {} runs past a {}-bit value",
                range.width,
                range.offset,
                self.width()
            );
        }
        // Walk from the least significant end, since the offset counts from
        // there and the segments run the other way.
        let mut low = 0;
        let mut taken: Vec<Segment> = Vec::new();
        for segment in self.segments.iter().rev() {
            let high = low + segment.width;
            if high > range.offset && low < end {
                let from = range.offset.saturating_sub(low);
                let to = (end - low).min(segment.width);
                taken.push(segment.slice(BitRange::new(from, to - from)));
            }
            low = high;
        }
        taken.reverse();
        let mut value = BitValue::default();
        for segment in taken {
            value.push(segment);
        }
        Ok(value)
    }

    /// Replace a run of bits with another value of the same width.
    pub fn splice(&self, offset: u32, value: &BitValue) -> Result<BitValue> {
        let range = BitRange::new(offset, value.width());
        let end = range
            .end()
            .with_context(|| format!("splice of {} bits at {offset} overflows", range.width))?;
        if end > self.width() {
            bail!(
                "splice of {} bits at {offset} runs past a {}-bit value",
                range.width,
                self.width()
            );
        }
        Ok(BitValue::join([
            self.slice(BitRange::new(end, self.width() - end))?,
            value.clone(),
            self.slice(BitRange::new(0, offset))?,
        ]))
    }

    /// A copy widened to a width, filled above with the given bits.
    pub fn extend(&self, target: u32, fill: Fill) -> Result<BitValue> {
        let pad = target
            .checked_sub(self.width())
            .with_context(|| format!("extension from {} bits to {target}", self.width()))?;
        let above = match fill {
            Fill::Zeros => BitValue::literal(0u32, pad)?,
            Fill::Ones => BitValue::ones(pad),
        };
        Ok(BitValue::join([above, self.clone()]))
    }

    /// A copy shifted towards the most significant end, taking in zeros.
    ///
    /// A shift of the width or more leaves nothing of the value behind.
    pub fn shift_left(&self, places: u32) -> Result<BitValue> {
        let width = self.width();
        let places = places.min(width);
        Ok(BitValue::join([
            self.slice(BitRange::new(0, width - places))?,
            BitValue::literal(0u32, places)?,
        ]))
    }

    /// A copy shifted towards the least significant end, taking in zeros.
    pub fn shift_right(&self, places: u32) -> Result<BitValue> {
        let width = self.width();
        let places = places.min(width);
        Ok(BitValue::join([
            BitValue::literal(0u32, places)?,
            self.slice(BitRange::new(places, width - places))?,
        ]))
    }

    /// A copy rotated towards the least significant end.
    ///
    /// Bits leaving one end re-enter at the other, so the distance counts
    /// modulo the width.
    pub fn rotate(&self, places: u32) -> Result<BitValue> {
        let width = self.width();
        if width == 0 {
            return Ok(self.clone());
        }
        let turned = places % width;
        Ok(BitValue::join([
            self.slice(BitRange::new(0, turned))?,
            self.slice(BitRange::new(turned, width - turned))?,
        ]))
    }

    /// Copies of this joined to fill a width.
    pub fn replicate(&self, target: u32) -> Result<BitValue> {
        let source = self.width();
        if source == 0 || !target.is_multiple_of(source) {
            bail!("replicating {source} bits to fill {target}");
        }
        Ok(BitValue::join((0..target / source).map(|_| self.clone())))
    }

    /// A copy with the order of its elements of a width reversed.
    pub fn reverse(&self, element: u32) -> Result<BitValue> {
        let width = self.width();
        if element == 0 || !width.is_multiple_of(element) {
            bail!("reversing {width} bits in elements of {element}");
        }
        // Taken from the least significant element upwards and joined most
        // significant first, which is the reversal.
        let elements = (0..width / element)
            .map(|index| self.slice(BitRange::new(index * element, element)))
            .collect::<Result<Vec<_>>>()?;
        Ok(BitValue::join(elements))
    }

    /// The expression this bitvector denotes.
    pub fn into_expr(self) -> Result<Expr> {
        let width = self.width();
        let mut parts = self
            .segments
            .into_iter()
            .map(Segment::into_expr)
            .collect::<Result<Vec<_>>>()?;
        match parts.len() {
            0 => Expr::bits(0u32, 0),
            1 => Ok(parts.remove(0)),
            _ => Ok(Expr::new(Ty::Bits(width), ExprKind::Concat(parts))),
        }
    }

    /// Append what an expression describes, flattening a concatenation.
    fn push_expr(&mut self, expr: Expr) -> Result<()> {
        let width = expr
            .ty
            .width()
            .with_context(|| format!("expression of type {} is not a bitvector", expr.ty))?;
        if width == 0 {
            return Ok(());
        }
        let Expr { ty, kind } = expr;
        match kind {
            ExprKind::Concat(parts) => parts.into_iter().try_for_each(|part| self.push_expr(part)),
            ExprKind::Bits(value) => {
                self.push(Segment::bits(value, width)?);
                Ok(())
            }
            kind => {
                self.push(Segment {
                    width,
                    value: SegmentValue::Expr(Expr::new(ty, kind)),
                });
                Ok(())
            }
        }
    }

    /// Append a segment, keeping the invariants.
    fn push(&mut self, segment: Segment) {
        if segment.width == 0 {
            return;
        }
        // Two adjacent literals merge, so a run of fixed bits in the
        // instruction word stays one segment rather than becoming many.
        let merged = match (self.segments.last(), segment.as_bits()) {
            (Some(last), Some(low)) => last.as_bits().map(|high| Segment {
                width: last.width + segment.width,
                value: SegmentValue::Bits((high << segment.width) | low),
            }),
            _ => None,
        };
        match merged {
            Some(one) => {
                self.segments.pop();
                self.segments.push(one);
            }
            None => self.segments.push(segment),
        }
    }
}

/// A label of an enumeration, which is a value of its own type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub name: Name,
    /// The enumeration the label belongs to.
    pub enumeration: Name,
}

/// What specialization knows about one value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Int(BigInt),
    Bool(bool),
    Label(Label),
    /// A bitvector, known segment by segment.
    Bits(BitValue),
    /// Several values at once, as a subprogram returns them.
    ///
    /// Never materialized: built by a return and consumed by a destructuring,
    /// so a tuple never has to be named.
    Tuple(Vec<Value>),
    /// A value only an expression describes: an integer, boolean, tuple or
    /// record whose value the encoding does not decide.
    Symbolic(Expr),
}

impl Value {
    /// An integer value.
    pub fn int(value: impl Into<BigInt>) -> Value {
        Value::Int(value.into())
    }

    /// A bitvector value of known bits.
    pub fn bits(value: impl Into<BigUint>, width: u32) -> Result<Value> {
        Ok(Value::Bits(BitValue::literal(value, width)?))
    }

    /// Whether two values of one type agree, where what is known settles it.
    ///
    /// As with [`BitValue::agrees`], comparing with `==` asks the other
    /// question, whether two representations are the same.
    pub fn agrees(&self, other: &Value) -> Option<bool> {
        match (self, other) {
            (Value::Int(left), Value::Int(right)) => Some(left == right),
            (Value::Bool(left), Value::Bool(right)) => Some(left == right),
            (Value::Label(left), Value::Label(right)) => Some(left == right),
            (Value::Bits(left), Value::Bits(right)) => left.agrees(right),
            _ => None,
        }
    }

    /// The value an expression describes.
    ///
    /// A bitvector-typed expression becomes [`Value::Bits`], so a bitvector
    /// has one representation rather than two.
    pub fn from_expr(expr: Expr) -> Result<Value> {
        Ok(match expr.ty.width() {
            Some(_) => Value::Bits(BitValue::from_expr(expr)?),
            None => Value::Symbolic(expr),
        })
    }

    pub fn as_int(&self) -> Option<&BigInt> {
        match self {
            Value::Int(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_bits(&self) -> Option<&BitValue> {
        match self {
            Value::Bits(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_label(&self) -> Option<&Label> {
        match self {
            Value::Label(label) => Some(label),
            _ => None,
        }
    }

    /// Whether the encoding decided this value outright.
    pub fn is_known(&self) -> bool {
        match self {
            Value::Int(_) | Value::Bool(_) | Value::Label(_) => true,
            Value::Bits(bits) => bits.is_literal(),
            Value::Tuple(parts) => parts.iter().all(Value::is_known),
            Value::Symbolic(_) => false,
        }
    }

    /// The elements, for a tuple.
    pub fn as_tuple(&self) -> Option<&[Value]> {
        match self {
            Value::Tuple(parts) => Some(parts),
            _ => None,
        }
    }

    /// The type this value has.
    pub fn ty(&self) -> Ty {
        match self {
            Value::Int(value) => Ty::int_exact(value.clone()),
            Value::Bool(_) => Ty::Bool,
            Value::Label(label) => Ty::Named(label.enumeration.clone()),
            Value::Bits(bits) => Ty::Bits(bits.width()),
            Value::Tuple(parts) => Ty::Tuple(parts.iter().map(Value::ty).collect()),
            Value::Symbolic(expr) => expr.ty.clone(),
        }
    }

    /// The expression this value denotes, at a type wider than its own.
    ///
    /// A binding may be declared at a type wider than the value it takes, and
    /// the expression carries the declared one. A type that does not cover the
    /// value's own is rejected.
    pub fn to_expr_at(&self, ty: &Ty) -> Result<Expr> {
        let own = self.ty();
        if !typing::covers(ty, &own) {
            bail!("a value of {own} taken at {ty}, which does not cover it");
        }
        let expr = self.clone().into_expr()?;
        Ok(Expr::new(ty.clone(), expr.kind))
    }

    /// The expression this value denotes.
    pub fn into_expr(self) -> Result<Expr> {
        Ok(match self {
            Value::Int(value) => Expr::int(value),
            Value::Bool(value) => Expr::bool(value),
            Value::Label(label) => {
                Expr::new(Ty::Named(label.enumeration), ExprKind::Label(label.name))
            }
            Value::Bits(bits) => bits.into_expr()?,
            Value::Tuple(_) => bail!("a tuple has no expression of its own"),
            Value::Symbolic(expr) => expr,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::BitValue;
    use crate::ir::{BitRange, Expr, ExprKind, Ty};
    use num_bigint::BigUint;

    /// The instruction word for a 32-bit ADCS: seventeen fixed bits and three
    /// five-bit fields.
    fn word() -> BitValue {
        BitValue::join([
            BitValue::literal(0b0011_1010_0000u32, 12).expect("fits"),
            BitValue::from_expr(Expr::var("Rm", Ty::Bits(5))).expect("a bitvector"),
            BitValue::literal(0u32, 6).expect("fits"),
            BitValue::from_expr(Expr::var("Rn", Ty::Bits(5))).expect("a bitvector"),
            BitValue::from_expr(Expr::var("Rd", Ty::Bits(5))).expect("a bitvector"),
        ])
    }

    /// A range lining up with one segment comes back whole; one crossing two
    /// splits.
    #[test]
    fn test_slicing_follows_the_segments() {
        let field = word()
            .slice(BitRange::new(0, 5))
            .expect("a five-bit slice")
            .into_expr()
            .expect("one segment");
        assert_eq!(field.kind, ExprKind::Var("Rd".to_string()));

        let across = word()
            .slice(BitRange::new(3, 4))
            .expect("a slice crossing Rn and Rd");
        assert_eq!(across.segments().len(), 2);
    }

    /// Adjacent literals merge, so a run of fixed bits stays one segment.
    #[test]
    fn test_adjacent_literals_merge() {
        let joined = BitValue::join([
            BitValue::literal(0b101u32, 3).expect("fits"),
            BitValue::literal(0b01u32, 2).expect("fits"),
        ]);
        assert_eq!(joined.segments().len(), 1);
        assert_eq!(joined.to_uint(), Some(BigUint::from(0b10101u32)));
        // The word's two literal runs do not touch, so they stay apart.
        assert_eq!(word().segments().len(), 5);
    }
}
