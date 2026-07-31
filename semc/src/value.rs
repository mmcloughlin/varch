//! What specialization knows about a value while it builds a residual.
//!
//! A bitvector arrives part known: some bits the encoding fixes, the rest left
//! to the operand. It is held as a list of segments, each either concrete bits
//! or an expression of known width, so one type covers fully known, fully
//! unknown and partly known. Slicing walks the list, so taking a field out of
//! the instruction word gives back that field rather than a slice expression
//! over a word.

use anyhow::{Context as _, Result, bail};
use num_bigint::{BigInt, BigUint};

use crate::ir::{BitRange, ConstraintKind, Expr, ExprKind, Name, Slice, Ty};

/// A bitvector held as a list of segments, most significant first.
///
/// Every constructor establishes three invariants: no segment is empty, none
/// is itself a concatenation, and no two adjacent segments are both literals.
/// Two bitvectors that mean the same thing therefore compare equal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitValue {
    segments: Vec<Expr>,
}

impl BitValue {
    /// A bitvector of a known value.
    pub fn literal(value: impl Into<BigUint>, width: u32) -> Result<Self> {
        if width == 0 {
            return Ok(Self { segments: vec![] });
        }
        Ok(Self {
            segments: vec![Expr::bits(value, width)?],
        })
    }

    /// The bitvector an expression describes, flattened into segments.
    pub fn from_expr(expr: Expr) -> Result<Self> {
        let width = expr
            .ty
            .width()
            .with_context(|| format!("expression of type {} is not a bitvector", expr.ty))?;
        if width == 0 {
            return Ok(Self { segments: vec![] });
        }
        let mut value = Self { segments: vec![] };
        value.push(expr);
        Ok(value)
    }

    /// Segments joined, most significant first.
    pub fn join(parts: impl IntoIterator<Item = BitValue>) -> Self {
        let mut value = Self { segments: vec![] };
        for part in parts {
            for segment in part.segments {
                value.push(segment);
            }
        }
        value
    }

    pub fn width(&self) -> u32 {
        self.segments
            .iter()
            .map(|segment| segment.ty.width().unwrap_or(0))
            .sum()
    }

    pub fn segments(&self) -> &[Expr] {
        &self.segments
    }

    /// The unsigned value, when every segment is a literal.
    pub fn to_uint(&self) -> Option<BigUint> {
        let mut value = BigUint::ZERO;
        for segment in &self.segments {
            value <<= segment.ty.width()?;
            value |= segment.as_bits()?;
        }
        Some(value)
    }

    /// The two's complement value, when every segment is a literal.
    pub fn to_int(&self) -> Option<BigInt> {
        let unsigned = BigInt::from(self.to_uint()?);
        let width = self.width();
        let sign = BigInt::from(1) << width.checked_sub(1)?;
        if unsigned < sign {
            return Some(unsigned);
        }
        Some(unsigned - (BigInt::from(1) << width))
    }

    /// The value of one bit, counted from the least significant end, when the
    /// segment holding it is a literal.
    ///
    /// Enough to settle a comparison between two part-known values: one pair
    /// of known bits that differ decides it whatever the rest holds.
    pub fn known_bit(&self, index: u32) -> Option<bool> {
        let mut low = 0;
        for segment in self.segments.iter().rev() {
            let span = segment.ty.width().unwrap_or(0);
            if index < low + span {
                return Some(segment.as_bits()?.bit(u64::from(index - low)));
            }
            low += span;
        }
        None
    }

    /// Whether every segment is a literal.
    pub fn is_literal(&self) -> bool {
        self.segments
            .iter()
            .all(|segment| segment.as_bits().is_some())
    }

    /// A run of bits taken out, counted from the least significant end.
    ///
    /// A range that lines up with one segment gives that segment back
    /// unchanged; one that crosses a boundary splits the segments it spans.
    pub fn slice(&self, range: BitRange) -> Result<BitValue> {
        let end = range
            .end()
            .context("slice runs past the end of the address space")?;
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
        let mut taken: Vec<BitValue> = Vec::new();
        for segment in self.segments.iter().rev() {
            let span = segment.ty.width().unwrap_or(0);
            let high = low + span;
            if high > range.offset && low < end {
                let from = range.offset.saturating_sub(low);
                let to = (end - low).min(span);
                taken.push(segment_slice(segment, BitRange::new(from, to - from))?);
            }
            low = high;
        }
        taken.reverse();
        Ok(BitValue::join(taken))
    }

    /// Replace a run of bits with another value of the same width.
    pub fn splice(&self, offset: u32, value: &BitValue) -> Result<BitValue> {
        let range = BitRange::new(offset, value.width());
        let end = range
            .end()
            .context("splice runs past the end of the address space")?;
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

    /// The residual expression this bitvector denotes.
    pub fn into_expr(self) -> Result<Expr> {
        let width = self.width();
        let mut segments = self.segments;
        match segments.len() {
            0 => Expr::bits(0u32, 0),
            1 => Ok(segments.remove(0)),
            _ => Ok(Expr::new(Ty::Bits(width), ExprKind::Concat(segments))),
        }
    }

    /// Append a segment, keeping the invariants.
    fn push(&mut self, segment: Expr) {
        let Expr { ty, kind } = segment;
        let width = ty.width().expect("a segment of a bitvector is a bitvector");
        if width == 0 {
            return;
        }
        if let ExprKind::Concat(parts) = kind {
            for part in parts {
                self.push(part);
            }
            return;
        }
        let segment = Expr::new(ty, kind);
        // Two adjacent literals merge, so a run of fixed bits in the
        // instruction word stays one segment rather than becoming many.
        if let Some(last) = self.segments.last()
            && let (Some(high), Some(low)) = (last.as_bits(), segment.as_bits())
        {
            let merged = (high << width) | low;
            let joined = last.ty.width().unwrap_or(0) + width;
            self.segments.pop();
            self.segments.push(
                Expr::bits(merged, joined).expect("a merged literal fits the widths it came from"),
            );
            return;
        }
        self.segments.push(segment);
    }
}

/// Take a run out of one segment.
fn segment_slice(segment: &Expr, range: BitRange) -> Result<BitValue> {
    let span = segment.ty.width().unwrap_or(0);
    if range.offset == 0 && range.width == span {
        return BitValue::from_expr(segment.clone());
    }
    match segment.as_bits() {
        Some(value) => {
            let mask = (BigUint::from(1u32) << range.width) - 1u32;
            BitValue::literal((value >> range.offset) & mask, range.width)
        }
        None => BitValue::from_expr(Expr::new(
            Ty::Bits(range.width),
            ExprKind::Slice(Slice {
                value: Box::new(segment.clone()),
                range,
            }),
        )),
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
    /// so the residual never has to name one.
    Tuple(Vec<Value>),
    /// A value only an expression describes: an integer, boolean, tuple or
    /// record whose value the encoding does not decide.
    Symbolic(Expr),
}

impl Value {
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
            Value::Int(value) => Ty::Int(ConstraintKind::exact(value.clone())),
            Value::Bool(_) => Ty::Bool,
            Value::Label(label) => Ty::Named(label.enumeration.clone()),
            Value::Bits(bits) => Ty::Bits(bits.width()),
            Value::Tuple(parts) => Ty::Tuple(parts.iter().map(Value::ty).collect()),
            Value::Symbolic(expr) => expr.ty.clone(),
        }
    }

    /// The residual expression this value denotes.
    pub fn into_expr(self) -> Result<Expr> {
        Ok(match self {
            Value::Int(value) => Expr::int(value),
            Value::Bool(value) => Expr::bool(value),
            Value::Label(label) => {
                Expr::new(Ty::Named(label.enumeration), ExprKind::Label(label.name))
            }
            Value::Bits(bits) => bits.into_expr()?,
            Value::Tuple(_) => bail!("a tuple has no residual expression of its own"),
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
