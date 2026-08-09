//! Taxonomy of the ASL subset not supported by specialization.
//!
//! When specialization cannot produce semantics for an encoding, it reports
//! which of the unsupported constructs it encountered.

use std::fmt;

/// A construct that specialization cannot translate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, strum::IntoStaticStr)]
#[strum(serialize_all = "kebab-case")]
pub enum Construct {
    /// A conditional whose condition is known only at runtime.
    SurvivingBranch,
    /// A conditional where one arm returns and the other carries on, so the
    /// value it hands back has no counterpart on the path that continues.
    MixedReturn,
    /// A return that cannot be moved into tail position, which is one inside a
    /// loop or a `try`.
    Escape,
    /// An exception thrown, an exception caught, or a `try` block.
    Exception,

    /// A loop whose trip count is known only at runtime.
    DynamicLoop,
    /// A call whose width parameter is known only at runtime, which cannot be
    /// inlined into semantics whose widths are integers.
    DynamicWidth,
    /// A slice whose position or width is known only at runtime.
    DynamicSlice,

    /// A local declared without an initialiser, which the reference fills with
    /// a value of its type.
    BaseValue,
    /// A record or exception built in the pseudocode.
    RecordValue,
    /// An array, which the target profile's pseudocode does not use.
    Array,

    /// A type the semantics have no form for.
    UnhandledType,
    /// An operator the semantics have no form for.
    UnhandledOperator,
    /// An expression form that specialization does not translate.
    UnhandledExpression,
    /// A statement form that specialization does not translate.
    UnhandledStatement,

    /// A subprogram the export gives no ASL for, and that the boundary table
    /// does not name.
    NoBody,
    /// A call nested deeper than specialization follows, which means a
    /// recursion.
    TooDeep,
    /// A counted loop longer than specialization unrolls.
    LoopTooLong,
    /// A rewrite that would exceed the limit on statements produced.
    TooLarge,
}

impl Construct {
    /// A short stable name, distinct for each construct.
    pub fn label(self) -> &'static str {
        self.into()
    }
}

impl fmt::Display for Construct {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// An unsupported construct, and the instance of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsupported {
    pub construct: Construct,
    pub detail: String,
    /// The subprograms being inlined when it was met, outermost first.
    ///
    /// A copy of the call stack specialization was inside. The export carries
    /// no source positions, so this is what says where.
    pub stack: Vec<String>,
}

impl Unsupported {
    /// A construct met somewhere not yet known.
    pub fn new(construct: Construct, detail: impl Into<String>) -> Unsupported {
        Unsupported {
            construct,
            detail: detail.into(),
            stack: Vec::new(),
        }
    }
}

impl fmt::Display for Unsupported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.construct, self.detail)?;
        if !self.stack.is_empty() {
            write!(f, " (in {})", self.stack.join(" -> "))?;
        }
        Ok(())
    }
}
