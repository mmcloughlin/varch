//! Taxonomy of the MRA source shapes classification does not support.
//!
//! When classification cannot classify an encoding, it reports which of the
//! unsupported shapes it met.

use std::fmt;

use mra::spec::{Asmtemplate, Notation, Placeholder};
use strum::IntoStaticStr;

/// A shape of the MRA source that classification has no rule for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, IntoStaticStr)]
#[strum(serialize_all = "kebab-case")]
pub enum Shape {
    /// A placeholder that is not a bracketed symbol, such as `SHUH`'s `PH`.
    Placeholder,
    /// An operand the instruction word does not encode.
    Unencoded,
    /// An operand encoded in slices of fields, or in several it cannot span.
    FieldExpression,
    /// A field setting the conversion to a bit pattern fails on, such as
    /// negated cells beside others.
    UnconvertedSetting,
    /// An operand in a field the encoding partly fixes, such as `<index>` in
    /// `imm5` at `x1000` in `UMOV_asimdins_X_x`.
    PartlyFixedField,
    /// An operand no rule classifies.
    UnknownOperand,
    /// A value table with a wildcard row, a symbol that makes no identifier,
    /// or a closing statement saying to write other values as a number.
    ValueTable,
    /// A value table with no name selected for its IR type.
    UnnamedValueTable,
    /// Operand prose the grammar does not recognise.
    Prose,
    /// A stated range from above zero.
    PositiveMinimum,
    /// A choice between spellings in braces with no parentheses, such as
    /// ISB's `{<option>|#<imm>}`.
    BracedChoice,
    /// A parenthesised choice other than a number written by name where a
    /// table gives one or a register in either of its widths, such as `MRS`'s
    /// `(<systemreg>|S<op0>_<op1>_<Cn>_<Cm>_<op2>)`.
    Alternation,
    /// A width specifier keyed other than on an enum or one bit of an
    /// immediate, or whose table closes with another statement.
    WidthSpecifier,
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

/// Why the MRA source could not be read.
#[derive(Debug)]
pub enum Error {
    /// A shape classification does not support.
    Unsupported(Unsupported),
    /// A defensive check the MRA fails.
    Failed(anyhow::Error),
}

impl From<anyhow::Error> for Error {
    fn from(error: anyhow::Error) -> Error {
        Error::Failed(error)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Return an unsupported shape from the enclosing function.
macro_rules! unsupported {
    ($shape:expr, $($arg:tt)*) => {
        return ::std::result::Result::Err($crate::support::Error::Unsupported(
            $crate::support::Unsupported {
                shape: $shape,
                detail: ::std::format!($($arg)*),
                within: ::std::vec::Vec::new(),
            },
        ))
    };
}

/// Return a failed defensive check from the enclosing function.
macro_rules! fail {
    ($($arg:tt)*) => {
        return ::std::result::Result::Err($crate::support::Error::Failed(::anyhow::anyhow!($($arg)*)))
    };
}

pub(crate) use {fail, unsupported};

/// A result whose error can be annotated with where it occurred.
pub(crate) trait Within<T> {
    /// Annotate any error with the part of the encoding it occurred within.
    fn within(self, part: impl Into<Part>) -> Result<T>;
}

impl<T> Within<T> for Result<T> {
    fn within(self, part: impl Into<Part>) -> Result<T> {
        match self {
            Ok(value) => Ok(value),
            Err(Error::Unsupported(mut unsupported)) => {
                unsupported.within.push(part.into());
                Err(Error::Unsupported(unsupported))
            }
            Err(Error::Failed(error)) => Err(Error::Failed(error.context(part.into()))),
        }
    }
}

/// An unsupported shape in an encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsupported {
    pub shape: Shape,
    /// The instance of the shape, such as the text of a value-table row.
    pub detail: String,
    /// The parts of the encoding it occurred within, most specific first.
    pub within: Vec<Part>,
}

impl fmt::Display for Unsupported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: ", self.shape)?;
        for part in self.within.iter().rev() {
            write!(f, "{part}: ")?;
        }
        f.write_str(&self.detail)
    }
}

/// A part of an encoding's MRA description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Template,
    Placeholder(Notation),
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Part::Template => f.write_str("assembly template"),
            Part::Placeholder(notation) => write!(f, "{notation}"),
        }
    }
}

impl From<&Asmtemplate> for Part {
    fn from(_: &Asmtemplate) -> Part {
        Part::Template
    }
}

impl From<&Placeholder> for Part {
    fn from(placeholder: &Placeholder) -> Part {
        Part::Placeholder(placeholder.notation.clone())
    }
}
