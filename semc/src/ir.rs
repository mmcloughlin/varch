//! The residual: what specializing an encoding's pseudocode leaves behind.
//!
//! A residual is a subset of ASL, and this type is the subset. A loop is not
//! expressible, a bitvector width is an integer rather than an expression,
//! and every expression carries the type the reference inferred for it.
//!
//! Nodes, operators and type constraints go by the reference's names, spelled
//! the Rust way.

use std::fmt::Display;
use std::str::FromStr;

use anyhow::{Result, bail};
use num_bigint::{BigInt, BigUint};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

// Unbounded integers are serialized as decimal text, so that a residual reads
// and diffs. `asl` keeps an equivalent pair for the reference's export format;
// the two stay separate because that format is pinned byte for byte by
// conformance and this one is not, so they are free to diverge.

/// Read one value back from its textual representation.
fn from_text<T, E>(text: &str) -> Result<T, E>
where
    T: FromStr,
    T::Err: Display,
    E: serde::de::Error,
{
    // Alternate form, so the cause survives into serde's error.
    text.parse()
        .map_err(|err| E::custom(format_args!("{err:#}")))
}

/// Deserialize a primitive type from its textual representation.
fn parse_text<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: FromStr,
    T::Err: Display,
{
    from_text(&String::deserialize(deserializer)?)
}

/// Serialize a primitive type to its textual representation.
fn write_text<S: Serializer, T: Display>(value: &T, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(value)
}

/// Deserialize a list of primitive types from their textual representations.
fn parse_texts<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: FromStr,
    T::Err: Display,
{
    Vec::<String>::deserialize(deserializer)?
        .iter()
        .map(|text| from_text(text))
        .collect()
}

/// Serialize a list of primitive types to their textual representations.
fn write_texts<S: Serializer, T: Display>(values: &[T], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(values.iter().map(T::to_string))
}

/// A name in a residual: a field of the encoding, or a local it binds.
pub type Name = String;

/// An inclusive range of integers.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Interval {
    #[serde(deserialize_with = "parse_text", serialize_with = "write_text")]
    pub low: BigInt,
    #[serde(deserialize_with = "parse_text", serialize_with = "write_text")]
    pub high: BigInt,
}

impl Interval {
    pub fn new(low: impl Into<BigInt>, high: impl Into<BigInt>) -> Self {
        Self {
            low: low.into(),
            high: high.into(),
        }
    }
}

/// One constraint on an integer, a value or a range.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IntConstraint {
    Exact(#[serde(deserialize_with = "parse_text", serialize_with = "write_text")] BigInt),
    Range(Interval),
}

/// How an integer type is constrained.
///
/// A register number is `integer{0..31}` and an operand size is
/// `integer{32,64}`; the union is held as the reference infers it rather than
/// widened to the interval covering it.
///
/// The reference's other two kinds cannot survive specialization: a pending
/// constraint is resolved by type checking, and a parameterized one names a
/// parameter, which has folded.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConstraintKind {
    /// The plain `integer`.
    UnConstrained,
    /// `integer{c, ...}`, the union of the constraints.
    WellConstrained(Vec<IntConstraint>),
}

impl ConstraintKind {
    /// The constraint on one known integer.
    pub fn exact(value: impl Into<BigInt>) -> Self {
        ConstraintKind::WellConstrained(vec![IntConstraint::Exact(value.into())])
    }

    /// The constraint on an integer known to lie in a range.
    pub fn range(low: impl Into<BigInt>, high: impl Into<BigInt>) -> Self {
        ConstraintKind::WellConstrained(vec![IntConstraint::Range(Interval::new(low, high))])
    }
}

/// A type in a residual.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ty {
    /// A bitvector, whose width is known because specialization resolved it.
    Bits(u32),
    Int(ConstraintKind),
    Bool,
    /// A string, which the architecture uses only to name an
    /// implementation-defined choice or a diagnostic.
    Str,
    Tuple(Vec<Ty>),
    /// A type the residual carries between boundary calls but never computes
    /// with: an enumeration, a record or an exception.
    Named(Name),
}

impl Ty {
    /// An integer with no constraint known.
    pub fn int() -> Ty {
        Ty::Int(ConstraintKind::UnConstrained)
    }

    /// The width, for a bitvector.
    pub fn width(&self) -> Option<u32> {
        match self {
            Ty::Bits(width) => Some(*width),
            _ => None,
        }
    }
}

/// A unary operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Unop {
    /// `!`, boolean inversion.
    Bnot,
    /// `-`, integer negation.
    Neg,
    /// `NOT`, bitwise inversion of a bitvector.
    Not,
}

/// A binary operator.
///
/// The bitwise and boolean operators are distinct and the reference's names
/// for them are easy to misread: `And` is bitwise, `Band` is boolean.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Binop {
    Add,
    Sub,
    Mul,
    /// `DIV`, exact division, which the architecture asserts is exact.
    Div,
    /// `DIVRM`, division rounding towards negative infinity.
    Divrm,
    /// The remainder that goes with [`Binop::Divrm`].
    Mod,
    Shl,
    Shr,
    Pow,
    /// `AND`, bitwise.
    And,
    /// `OR`, bitwise.
    Or,
    /// `XOR`, bitwise.
    Xor,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    /// `&&`, boolean. Both operands are evaluated.
    Band,
    /// `||`, boolean.
    Bor,
    /// `==>`, boolean implication.
    Impl,
    /// `<=>`, boolean equivalence.
    Beq,
}

/// What a callee may do, as the reference declares it.
///
/// Read from the subprogram's qualifier rather than inferred.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// `pure`: reads no state, writes none, and cannot depart.
    Pure,
    /// `readonly`: may read state, but writes none and cannot depart.
    ReadOnly,
    /// `noreturn`: always departs, so nothing after it runs. `Undefined` is
    /// declared this way.
    NoReturn,
    /// Unqualified: may write state or depart. `EndOfDecode` is one of these.
    Unrestricted,
}

/// A call to something the residual does not translate.
///
/// The name is the one the source writes, not the overload-mangled one type
/// checking produces; which overload was meant follows from the node the call
/// sits in. Parameters are integers, since a parameter that did not fold is a
/// specialization failure.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Call {
    pub name: Name,
    pub effect: Effect,
    #[serde(deserialize_with = "parse_texts", serialize_with = "write_texts")]
    pub params: Vec<BigInt>,
    pub args: Vec<Expr>,
}

impl Call {
    /// A call to a subprogram the source writes without parameters.
    pub fn new(name: impl Into<Name>, effect: Effect, args: Vec<Expr>) -> Self {
        Self {
            name: name.into(),
            effect,
            params: Vec::new(),
            args,
        }
    }

    pub fn with_params(
        name: impl Into<Name>,
        effect: Effect,
        params: impl IntoIterator<Item = impl Into<BigInt>>,
        args: Vec<Expr>,
    ) -> Self {
        Self {
            params: params.into_iter().map(Into::into).collect(),
            ..Call::new(name, effect, args)
        }
    }
}

/// A run of bits, counted from the least significant end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BitRange {
    pub offset: u32,
    pub width: u32,
}

impl BitRange {
    pub fn new(offset: u32, width: u32) -> Self {
        Self { offset, width }
    }

    /// One past the most significant bit taken.
    pub fn end(&self) -> Option<u32> {
        self.offset.checked_add(self.width)
    }
}

/// A run of bits taken out of a value.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Slice {
    pub value: Box<Expr>,
    pub range: BitRange,
}

/// A unary operation.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Unary {
    pub op: Unop,
    pub operand: Box<Expr>,
}

/// A binary operation.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Binary {
    pub op: Binop,
    pub left: Box<Expr>,
    pub right: Box<Expr>,
}

/// A field taken out of a record the residual carries but does not build.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GetField {
    pub value: Box<Expr>,
    pub field: Name,
}

/// A read of named machine state, or of some of its fields.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Read {
    pub state: Name,
    /// The fields read, concatenated most significant first. Empty reads the
    /// whole of it.
    pub fields: Vec<Name>,
}

/// An expression, and the type the reference inferred for it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Expr {
    pub ty: Ty,
    pub kind: ExprKind,
}

/// What an expression is.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExprKind {
    Int(#[serde(deserialize_with = "parse_text", serialize_with = "write_text")] BigInt),
    Bool(bool),
    /// A bitvector literal, held as its value at the type's width.
    Bits(#[serde(deserialize_with = "parse_text", serialize_with = "write_text")] BigUint),
    /// A label of an enumeration.
    Label(Name),
    Str(String),
    Var(Name),
    Unop(Unary),
    Binop(Binary),
    /// A function or accessor read. A call for its effect is [`Stmt::Call`],
    /// and an accessor write is [`Stmt::Assign`].
    Call(Call),
    Slice(Slice),
    /// Bitvectors joined, most significant first.
    Concat(Vec<Expr>),
    GetField(GetField),
    Read(Read),
    /// A value the architecture leaves unconstrained.
    Arbitrary,
}

impl Expr {
    pub fn new(ty: Ty, kind: ExprKind) -> Self {
        Self { ty, kind }
    }

    pub fn int(value: impl Into<BigInt>) -> Self {
        Expr::new(Ty::int(), ExprKind::Int(value.into()))
    }

    pub fn bool(value: bool) -> Self {
        Expr::new(Ty::Bool, ExprKind::Bool(value))
    }

    /// A bitvector literal, rejecting a value that does not fit the width.
    pub fn bits(value: impl Into<BigUint>, width: u32) -> Result<Self> {
        let value = value.into();
        if value >= BigUint::from(1u32) << width {
            bail!("bitvector literal {value} does not fit {width} bits");
        }
        Ok(Expr::new(Ty::Bits(width), ExprKind::Bits(value)))
    }

    pub fn var(name: impl Into<Name>, ty: Ty) -> Self {
        Expr::new(ty, ExprKind::Var(name.into()))
    }

    /// A call in expression position, at the type the callee returns.
    pub fn call(ty: Ty, call: Call) -> Self {
        Expr::new(ty, ExprKind::Call(call))
    }

    /// A binary operation, at the type the reference inferred for it.
    pub fn binop(ty: Ty, op: Binop, left: Expr, right: Expr) -> Self {
        let binary = Binary {
            op,
            left: Box::new(left),
            right: Box::new(right),
        };
        Expr::new(ty, ExprKind::Binop(binary))
    }

    /// The bitvector value, when this is a literal one.
    pub fn as_bits(&self) -> Option<&BigUint> {
        match &self.kind {
            ExprKind::Bits(value) => Some(value),
            _ => None,
        }
    }
}

/// A name and its type.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub name: Name,
    pub ty: Ty,
}

impl Field {
    pub fn new(name: impl Into<Name>, ty: Ty) -> Self {
        Self {
            name: name.into(),
            ty,
        }
    }
}

/// What a tuple destructuring binds one element to.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Binder {
    Bind(Field),
    /// The element the source discarded.
    Discard,
}

/// A local bound to a value.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Let {
    pub name: Name,
    pub ty: Ty,
    pub value: Expr,
}

/// Several locals bound from one tuple-valued expression.
///
/// The only way a tuple is taken apart. There is no projection node, since
/// ASL has no syntax for one, so a subprogram returning several values is
/// bound here and its elements referred to by name.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LetTuple {
    pub binders: Vec<Binder>,
    pub value: Expr,
}

/// A write through an accessor: `X{32}(d) = value`.
///
/// The value is held apart from the accessor's own arguments, where the
/// reference desugars the two into one argument list.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Assign {
    pub name: Name,
    #[serde(deserialize_with = "parse_texts", serialize_with = "write_texts")]
    pub params: Vec<BigInt>,
    pub args: Vec<Expr>,
    pub value: Expr,
}

impl Assign {
    pub fn new(
        name: impl Into<Name>,
        params: impl IntoIterator<Item = impl Into<BigInt>>,
        args: Vec<Expr>,
        value: Expr,
    ) -> Self {
        Self {
            name: name.into(),
            params: params.into_iter().map(Into::into).collect(),
            args,
            value,
        }
    }
}

/// A write to named machine state, or to some of its fields.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Write {
    pub state: Name,
    /// The fields written, taken from the value most significant first. Empty
    /// writes the whole of it.
    pub fields: Vec<Name>,
    pub value: Expr,
}

/// How a block leaves.
///
/// Not derivable from the statements: an encoding usually rejects by calling
/// `EndOfDecode`, which the reference leaves unqualified, so nothing in the
/// call marks it as a departure.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Exit {
    /// Falls through, handing back one value per name the enclosing
    /// conditional binds. Empty at the top level, and for an arm that only
    /// has an effect.
    Yield(Vec<Expr>),
    /// Does not fall through, because the last statement departed.
    Halt,
}

/// A statement list and how it leaves.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub exit: Exit,
}

impl Block {
    /// A block that falls through, deciding nothing.
    pub fn plain(stmts: Vec<Stmt>) -> Self {
        Block {
            stmts,
            exit: Exit::Yield(Vec::new()),
        }
    }

    /// A block that falls through, handing back the values it decided.
    pub fn yielding(stmts: Vec<Stmt>, values: Vec<Expr>) -> Self {
        Block {
            stmts,
            exit: Exit::Yield(values),
        }
    }

    /// A block whose last statement departed.
    pub fn halting(stmts: Vec<Stmt>) -> Self {
        Block {
            stmts,
            exit: Exit::Halt,
        }
    }

    /// The values this block hands back, or none if it departs.
    pub fn values(&self) -> Option<&[Expr]> {
        match &self.exit {
            Exit::Yield(values) => Some(values),
            Exit::Halt => None,
        }
    }
}

/// A conditional whose guard the encoding did not decide.
///
/// The names it binds are the ones its arms decide, and each arm that falls
/// through hands back one value for each. An arm that departs hands back
/// nothing. [`If::new`] checks the counts agree.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct If {
    pub binds: Vec<Field>,
    pub guard: Expr,
    pub then: Block,
    pub otherwise: Block,
}

impl If {
    /// A conditional, rejecting an arm that hands back the wrong number of
    /// values.
    pub fn new(binds: Vec<Field>, guard: Expr, then: Block, otherwise: Block) -> Result<Self> {
        for (arm, block) in [("then", &then), ("else", &otherwise)] {
            if let Some(values) = block.values()
                && values.len() != binds.len()
            {
                bail!(
                    "the {arm} arm hands back {} values for {} bound names",
                    values.len(),
                    binds.len()
                );
            }
        }
        Ok(If {
            binds,
            guard,
            then,
            otherwise,
        })
    }
}

/// A statement.
///
/// There is no loop, no sequencing node, and no assignment to a local, since
/// specialization binds each name once. That last one is a property
/// specialization maintains rather than one this type enforces: nothing here
/// stops two bindings sharing a name.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stmt {
    Let(Let),
    LetTuple(LetTuple),
    /// A call made for its effect.
    Call(Call),
    Assign(Assign),
    Write(Write),
    If(If),
    /// A condition the architecture asserts and specialization could not
    /// discharge.
    Assert(Expr),
}

/// One encoding's semantics, with everything the encoding decided folded away.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Residual {
    /// The encoding this was specialized for.
    pub encoding: Name,
    /// The bundle function it was specialized from.
    pub function: Name,
    /// The encoding's free fields, which are the residual's parameters.
    pub params: Vec<Field>,
    pub body: Block,
}

// Conversions from the reference's declarations.

impl Effect {
    /// What a subprogram's qualifier says it may do.
    pub fn from_asl(qualifier: Option<asl::ast::FuncQualifier>) -> Effect {
        match qualifier {
            Some(asl::ast::FuncQualifier::Pure) => Effect::Pure,
            Some(asl::ast::FuncQualifier::Readonly) => Effect::ReadOnly,
            Some(asl::ast::FuncQualifier::Noreturn) => Effect::NoReturn,
            None => Effect::Unrestricted,
        }
    }
}

impl Unop {
    /// The residual operator for one of the reference's.
    pub fn from_asl(op: asl::ast::Unop) -> Unop {
        match op {
            asl::ast::Unop::Bnot => Unop::Bnot,
            asl::ast::Unop::Neg => Unop::Neg,
            asl::ast::Unop::Not => Unop::Not,
        }
    }
}

impl Binop {
    /// The residual operator for one of the reference's.
    ///
    /// Concatenation is [`ExprKind::Concat`] rather than an operator, since
    /// the reference spells the bitvector and string forms the same way and
    /// tells them apart by operand type.
    pub fn from_asl(op: asl::ast::Binop) -> Result<Binop> {
        use asl::ast::Binop as A;
        Ok(match op {
            A::Add => Binop::Add,
            A::Sub => Binop::Sub,
            A::Mul => Binop::Mul,
            A::Div => Binop::Div,
            A::Divrm => Binop::Divrm,
            A::Mod => Binop::Mod,
            A::Shl => Binop::Shl,
            A::Shr => Binop::Shr,
            A::Pow => Binop::Pow,
            A::And => Binop::And,
            A::Or => Binop::Or,
            A::Xor => Binop::Xor,
            A::Eq => Binop::Eq,
            A::Ne => Binop::Ne,
            A::Lt => Binop::Lt,
            A::Le => Binop::Le,
            A::Gt => Binop::Gt,
            A::Ge => Binop::Ge,
            A::Band => Binop::Band,
            A::Bor => Binop::Bor,
            A::Impl => Binop::Impl,
            A::Beq => Binop::Beq,
            // Real division and string concatenation have no residual form,
            // and bit clear is internal to the reference, never written in
            // source.
            A::BvConcat | A::StrConcat | A::Rdiv | A::Bic => {
                bail!("the reference operator {op:?} has no residual form")
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Block, Expr, Field, If, Ty};

    /// An arm that departs is exempt: it never reaches the point of handing
    /// anything back.
    #[test]
    fn test_an_arm_hands_back_one_value_per_bound_name() {
        let bind = || vec![Field::new("x", Ty::Bits(1))];
        let one = || Block::yielding(vec![], vec![Expr::bits(1u32, 1).expect("fits")]);
        let err = If::new(bind(), Expr::bool(true), one(), Block::plain(vec![]))
            .expect_err("the else arm decides nothing");
        assert!(
            format!("{err:#}").contains("hands back 0 values"),
            "{err:#}"
        );
        If::new(bind(), Expr::bool(true), Block::halting(vec![]), one())
            .expect("a departing arm decides nothing");
    }
}
