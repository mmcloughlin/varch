//! Taxonomy of the MRA source shapes classification does not support.
//!
//! When classification cannot classify an encoding, it reports which of the
//! unsupported shapes it met.

use std::fmt;

use mra::spec::Notation;
use strum::IntoStaticStr;

/// A shape of the MRA source that classification has no rule for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, IntoStaticStr)]
#[strum(serialize_all = "kebab-case")]
pub enum Shape {
    /// A placeholder that is not a bracketed symbol, such as `SHUH`'s `PH`.
    Placeholder,
    /// An operand the instruction word does not encode.
    Unencoded,
    /// An operand encoded in an expression over fields.
    FieldExpression,
    /// A field setting the conversion to a bit pattern fails on, such as a
    /// `!=` constraint.
    UnconvertedSetting,
    /// An operand in a field the encoding partly fixes.
    PartlyFixedField,
    /// An operand no rule classifies.
    UnknownOperand,
    /// A value table with a wildcard row, or with a symbol that makes no
    /// identifier.
    ValueTable,
    /// Operand prose the grammar does not recognise.
    Prose,
    /// A stated range that does not start at zero.
    RangeMinimum,
}

impl Shape {
    /// A short stable name, distinct for each shape.
    pub fn label(self) -> &'static str {
        self.into()
    }
}

impl fmt::Display for Shape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Why classification declines an operand: the shape, and the instance of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason {
    pub shape: Shape,
    pub detail: String,
}

/// An operand in a shape classification does not support.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsupported {
    pub operand: Notation,
    pub reason: Reason,
}

impl fmt::Display for Unsupported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Reason { shape, detail } = &self.reason;
        write!(f, "{shape}: `{}`: {detail}", self.operand)
    }
}
