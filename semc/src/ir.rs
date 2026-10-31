//! Semantics Intermediate Representation.
//!
//! A semantics program in the subset of ASL that partial evaluation leaves as a
//! residual once an encoding's bits are fixed.
//!
//! Semantics are loop-free, in SSA form (each name bound once), with
//! bitvector types resolved to concrete widths.

use std::fmt::Display;
use std::ops::RangeInclusive;
use std::str::FromStr;

use anyhow::{Result, bail};
use asl::{ast, program};
use num_bigint::{BigInt, BigUint};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

// Arbitrary-precision integers are serialized as numeric strings.
//
// The following helpers bridge between serde's serialization and
// FromStr/Display traits, as implemented by the `num_bigint` types.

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

/// A name, for example an encoding field or local variable.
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

impl IntConstraint {
    /// Reports whether this constraint allows everything another does.
    pub fn covers(&self, other: &Self) -> bool {
        let allowed = self.allowed();
        let narrower = other.allowed();
        allowed.start() <= narrower.start() && narrower.end() <= allowed.end()
    }

    /// The range of integers this allows.
    fn allowed(&self) -> RangeInclusive<&BigInt> {
        match self {
            Self::Exact(value) => value..=value,
            Self::Range(range) => &range.low..=&range.high,
        }
    }
}

/// How an integer type is constrained.
///
/// A register index is `integer{0..31}`, an operand size `integer{32,64}`.
/// ASL's other two kinds cannot survive specialization.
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

    /// Reports whether every value this allows is non-negative.
    pub fn is_nonnegative(&self) -> bool {
        match self {
            ConstraintKind::UnConstrained => false,
            ConstraintKind::WellConstrained(constraints) => {
                !constraints.is_empty()
                    && constraints
                        .iter()
                        .all(|one| **one.allowed().start() >= BigInt::ZERO)
            }
        }
    }

    /// The narrowest interval holding every value this allows, where it is
    /// constrained.
    pub fn bounds(&self) -> Option<Interval> {
        let ConstraintKind::WellConstrained(constraints) = self else {
            return None;
        };
        let low = constraints.iter().map(|one| *one.allowed().start()).min()?;
        let high = constraints.iter().map(|one| *one.allowed().end()).max()?;
        Some(Interval::new(BigInt::clone(low), BigInt::clone(high)))
    }
}

/// A type.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ty {
    /// A bitvector with concrete width resolved by specialization.
    Bits(u32),
    Int(ConstraintKind),
    Bool,
    /// A string.
    ///
    /// The only use of strings in the architecture ASL is for a diagnostic or
    /// implementation-defined choice.
    Str,
    Tuple(Vec<Ty>),
    /// A named type, carried but never computed with.
    ///
    /// Enumerations, records and exceptions only pass between calls, so the
    /// name is all there is: nothing constructs one, and a field is the only
    /// thing read out of one.
    Named(Name),
}

impl Ty {
    /// An integer with no constraint.
    pub fn int() -> Ty {
        Ty::Int(ConstraintKind::UnConstrained)
    }

    /// An integer known exactly.
    pub fn int_exact(value: impl Into<BigInt>) -> Ty {
        Ty::Int(ConstraintKind::exact(value))
    }

    /// An integer known to lie in a range.
    pub fn int_range(low: impl Into<BigInt>, high: impl Into<BigInt>) -> Ty {
        Ty::Int(ConstraintKind::range(low, high))
    }

    /// Whether this and another type are of one kind, which disregards an
    /// integer's constraint.
    ///
    /// A register index is `integer{0..31}` and an operand size
    /// `integer{32,64}`, so two integers an operator takes together rarely
    /// carry the same constraint.
    pub fn same_kind(&self, other: &Ty) -> bool {
        match (self, other) {
            (Ty::Int(_), Ty::Int(_)) => true,
            _ => self == other,
        }
    }

    /// Width of a bitvector.
    pub fn width(&self) -> Option<u32> {
        match self {
            Ty::Bits(width) => Some(*width),
            _ => None,
        }
    }

    /// Bounds of a constrained integer.
    pub fn bounds(&self) -> Option<Interval> {
        match self {
            Ty::Int(constraint) => constraint.bounds(),
            _ => None,
        }
    }

    /// The name of a named type.
    pub fn named(&self) -> Option<&Name> {
        match self {
            Ty::Named(name) => Some(name),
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

/// An effect a callee may have.
///
/// Derived from an ASL subprogram's qualifier.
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

/// One of several subprograms sharing a name.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Overload {
    pub name: Name,
    /// The overload number type checking assigns.
    pub index: usize,
}

/// The name of an ASL subprogram, and which overload it resolved to.
///
/// A name alone does not identify a subprogram: `AddressAdd` names two, both
/// three-argument functions differing only in argument types.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FuncName {
    /// A name ASL declares once, so no resolution was needed.
    Plain(Name),
    Overloaded(Overload),
}

impl FuncName {
    /// The name as the source writes it.
    pub fn name(&self) -> &Name {
        match self {
            FuncName::Plain(name) => name,
            FuncName::Overloaded(overload) => &overload.name,
        }
    }

    /// One of a name's overloads by its overload number.
    pub fn overloaded(name: impl Into<Name>, index: usize) -> Self {
        FuncName::Overloaded(Overload {
            name: name.into(),
            index,
        })
    }
}

impl<T: Into<Name>> From<T> for FuncName {
    fn from(name: T) -> Self {
        FuncName::Plain(name.into())
    }
}

/// A call to an ASL subprogram whose body is not part of this program.
///
/// A consumer supplies the meaning of each one.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Call {
    pub callee: FuncName,
    pub effect: Effect,
    #[serde(deserialize_with = "parse_texts", serialize_with = "write_texts")]
    pub params: Vec<BigInt>,
    pub args: Vec<Expr>,
}

impl Call {
    /// A call to a subprogram the source writes without parameters.
    pub fn new(callee: impl Into<FuncName>, effect: Effect, args: Vec<Expr>) -> Self {
        Self {
            callee: callee.into(),
            effect,
            params: Vec::new(),
            args,
        }
    }

    pub fn with_params(
        callee: impl Into<FuncName>,
        effect: Effect,
        params: impl IntoIterator<Item = impl Into<BigInt>>,
        args: Vec<Expr>,
    ) -> Self {
        Self {
            params: params.into_iter().map(Into::into).collect(),
            ..Call::new(callee, effect, args)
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

/// One bit taken out of a bitvector at a position known only at runtime.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Bit {
    pub value: Box<Expr>,
    pub index: Box<Expr>,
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

/// A field taken out of a record that is carried but never built.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GetField {
    pub value: Box<Expr>,
    pub field: Name,
}

/// The part of machine state accessed by a read or write.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    /// The whole of it.
    Whole,
    /// Named fields of a collection, ordered most significant first.
    Fields(Vec<Name>),
}

/// A read of named machine state, or of some of its fields.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Read {
    pub state: Name,
    pub access: Access,
}

/// An expression, and the type ASL infers for it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Expr {
    pub ty: Ty,
    pub kind: ExprKind,
}

/// A kind of expression.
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
    /// An asserting type conversion, `e as ty`, which ASL shortens to ATC.
    ///
    /// It does two things: it asserts at runtime that the operand is of the
    /// type, and it takes that type rather than the operand's. That type is
    /// this expression's own, so the variant holds only the operand.
    Atc(Box<Expr>),
    /// A function or accessor read. A call for its effect is [`Stmt::Call`],
    /// and an accessor write is [`Stmt::Assign`].
    Call(Call),
    Slice(Slice),
    /// One bit of a bitvector at a position known only at runtime.
    ///
    /// A run at a fixed position is a slice, and a wider run at a runtime
    /// position is a shift sliced at zero.
    Bit(Bit),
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

    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the parameter is the boolean literal this constructs"
    )]
    pub fn bool(value: bool) -> Self {
        Expr::new(Ty::Bool, ExprKind::Bool(value))
    }

    /// A bitvector literal, rejecting a value that does not fit the width.
    pub fn bits(value: impl Into<BigUint>, width: u32) -> Result<Self> {
        let value = value.into();
        if value >= BigUint::ONE << width {
            bail!("bitvector literal {value} does not fit {width} bits");
        }
        Ok(Expr::new(Ty::Bits(width), ExprKind::Bits(value)))
    }

    pub fn var(name: impl Into<Name>, ty: Ty) -> Self {
        Expr::new(ty, ExprKind::Var(name.into()))
    }

    /// A read of machine state, at the type ASL infers for it.
    pub fn read(state: impl Into<Name>, access: Access, ty: Ty) -> Self {
        let read = Read {
            state: state.into(),
            access,
        };
        Expr::new(ty, ExprKind::Read(read))
    }

    /// A call in expression position, at the type the callee returns.
    pub fn call(ty: Ty, call: Call) -> Self {
        Expr::new(ty, ExprKind::Call(call))
    }

    /// A unary operation, at the type ASL infers for it.
    pub fn unop(ty: Ty, op: Unop, operand: Expr) -> Self {
        let unary = Unary {
            op,
            operand: Box::new(operand),
        };
        Expr::new(ty, ExprKind::Unop(unary))
    }

    /// A binary operation, at the type ASL infers for it.
    pub fn binop(ty: Ty, op: Binop, left: Expr, right: Expr) -> Self {
        let binary = Binary {
            op,
            left: Box::new(left),
            right: Box::new(right),
        };
        Expr::new(ty, ExprKind::Binop(binary))
    }

    /// A value at the type the source asserted for it.
    pub fn atc(ty: Ty, value: Expr) -> Self {
        Expr::new(ty, ExprKind::Atc(Box::new(value)))
    }

    /// The bitvector value, when this is a literal one.
    pub fn as_bits(&self) -> Option<&BigUint> {
        match &self.kind {
            ExprKind::Bits(value) => Some(value),
            _ => None,
        }
    }

    /// The name, when this is a bare variable.
    pub fn as_var(&self) -> Option<&Name> {
        match &self.kind {
            ExprKind::Var(name) => Some(name),
            _ => None,
        }
    }

    /// The expressions this one is built from.
    pub fn operands(&self) -> Vec<&Expr> {
        match &self.kind {
            ExprKind::Unop(unary) => vec![&unary.operand],
            ExprKind::Binop(binary) => vec![&binary.left, &binary.right],
            ExprKind::Atc(value) => vec![value],
            ExprKind::Call(call) => call.args.iter().collect(),
            ExprKind::Slice(slice) => vec![&slice.value],
            ExprKind::Bit(bit) => vec![&bit.value, &bit.index],
            ExprKind::Concat(parts) => parts.iter().collect(),
            ExprKind::GetField(field) => vec![&field.value],
            ExprKind::Int(_)
            | ExprKind::Bool(_)
            | ExprKind::Bits(_)
            | ExprKind::Label(_)
            | ExprKind::Str(_)
            | ExprKind::Var(_)
            | ExprKind::Read(_)
            | ExprKind::Arbitrary => Vec::new(),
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
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LetTuple {
    pub binders: Vec<Binder>,
    pub value: Expr,
}

impl LetTuple {
    /// The fields it binds, leaving out the elements the source discarded.
    pub fn binds(&self) -> impl Iterator<Item = &Field> {
        self.binders.iter().filter_map(|binder| match binder {
            Binder::Bind(field) => Some(field),
            Binder::Discard => None,
        })
    }
}

/// A write through an accessor: `X{32}(d) = value`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Assign {
    pub callee: FuncName,
    #[serde(deserialize_with = "parse_texts", serialize_with = "write_texts")]
    pub params: Vec<BigInt>,
    pub args: Vec<Expr>,
    pub value: Expr,
}

impl Assign {
    pub fn new(
        callee: impl Into<FuncName>,
        params: impl IntoIterator<Item = impl Into<BigInt>>,
        args: Vec<Expr>,
        value: Expr,
    ) -> Self {
        Self {
            callee: callee.into(),
            params: params.into_iter().map(Into::into).collect(),
            args,
            value,
        }
    }

    /// The write's arguments in the order the source writes them: the
    /// accessor's own, and then the value assigned.
    pub fn accessor_args(&self) -> impl Iterator<Item = &Expr> {
        self.args.iter().chain([&self.value])
    }
}

/// A write to named machine state, or to some of its fields.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Write {
    pub state: Name,
    pub access: Access,
    pub value: Expr,
}

/// How a block exits.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Exit {
    /// Falls through, yielding one value per name the enclosing
    /// conditional binds. Empty at the top level, and for an arm that only
    /// has an effect.
    Yield(Vec<Expr>),
    /// Does not fall through, because the last statement halted execution.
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
    /// A block that falls through, yielding nothing.
    pub fn plain(stmts: Vec<Stmt>) -> Self {
        Block {
            stmts,
            exit: Exit::Yield(Vec::new()),
        }
    }

    /// A block that falls through, yielding the given values.
    pub fn yielding(stmts: Vec<Stmt>, values: Vec<Expr>) -> Self {
        Block {
            stmts,
            exit: Exit::Yield(values),
        }
    }

    /// A block whose last statement halted.
    pub fn halting(stmts: Vec<Stmt>) -> Self {
        Block {
            stmts,
            exit: Exit::Halt,
        }
    }

    /// The values this block yields, or none if it halts.
    pub fn values(&self) -> Option<&[Expr]> {
        match &self.exit {
            Exit::Yield(values) => Some(values),
            Exit::Halt => None,
        }
    }

    /// Whether this block yields its values and does nothing else.
    pub fn yields_only(&self) -> bool {
        self.stmts.is_empty() && self.values().is_some()
    }

    /// Whether this block does nothing at all.
    ///
    /// Never true of a block that halts, since halting is something.
    pub fn is_noop(&self) -> bool {
        self.stmts.is_empty() && self.values().is_some_and(<[Expr]>::is_empty)
    }

    /// Reports whether the block halts rather than falling through.
    pub fn halts(&self) -> bool {
        match self.exit {
            Exit::Halt => true,
            Exit::Yield(_) => false,
        }
    }

    /// The statement that halted the block, or nothing where it falls through.
    pub fn halted_by(&self) -> Option<&Stmt> {
        match self.exit {
            Exit::Halt => self.stmts.last(),
            Exit::Yield(_) => None,
        }
    }

    /// Reports whether every path through the block is undefined.
    ///
    /// A block that falls through is not, whatever it holds, since execution
    /// goes on past it.
    pub fn is_undefined(&self) -> bool {
        self.halted_by().is_some_and(Stmt::is_undefined)
    }
}

/// A conditional statement.
///
/// The names it binds are the ones its arms yield, and each arm that falls
/// through yields one value for each. An arm that halts yields nothing.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct If {
    pub binds: Vec<Field>,
    pub cond: Expr,
    pub then: Block,
    pub otherwise: Block,
}

impl If {
    /// A conditional, rejecting an arm that yields the wrong number of
    /// values.
    pub fn new(binds: Vec<Field>, cond: Expr, then: Block, otherwise: Block) -> Result<Self> {
        for (arm, block) in [("then", &then), ("else", &otherwise)] {
            if let Some(values) = block.values()
                && values.len() != binds.len()
            {
                bail!(
                    "the {arm} arm yields {} values for {} bound names",
                    values.len(),
                    binds.len()
                );
            }
        }
        Ok(If {
            binds,
            cond,
            then,
            otherwise,
        })
    }

    /// Whether each arm is a value expression.
    pub fn is_value_expr(&self) -> bool {
        !self.binds.is_empty() && self.then.yields_only() && self.otherwise.yields_only()
    }

    /// Reports whether both arms halt.
    pub fn halts(&self) -> bool {
        self.then.halts() && self.otherwise.halts()
    }

    /// Reports whether both arms are undefined.
    pub fn is_undefined(&self) -> bool {
        self.then.is_undefined() && self.otherwise.is_undefined()
    }
}

/// A statement.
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
    /// A case the architecture says cannot arise, which ends the path here.
    Unreachable,
    /// An undefined instruction, which ends the path here.
    Undefined,
}

impl Stmt {
    /// Reports whether a statement ends the path it is on.
    pub fn halts(&self) -> bool {
        match self {
            Stmt::Call(call) => call.effect == Effect::NoReturn,
            Stmt::If(conditional) => conditional.halts(),
            Stmt::Unreachable | Stmt::Undefined => true,
            Stmt::Let(_)
            | Stmt::LetTuple(_)
            | Stmt::Assign(_)
            | Stmt::Write(_)
            | Stmt::Assert(_) => false,
        }
    }

    /// Reports whether every path through the statement is undefined.
    pub fn is_undefined(&self) -> bool {
        match self {
            Stmt::Undefined => true,
            Stmt::If(conditional) => conditional.is_undefined(),
            Stmt::Let(_)
            | Stmt::LetTuple(_)
            | Stmt::Call(_)
            | Stmt::Assign(_)
            | Stmt::Write(_)
            | Stmt::Assert(_)
            | Stmt::Unreachable => false,
        }
    }

    /// The expressions the statement holds itself.
    pub fn exprs(&self) -> Vec<&Expr> {
        match self {
            Stmt::Let(binding) => vec![&binding.value],
            Stmt::LetTuple(binding) => vec![&binding.value],
            Stmt::Call(call) => call.args.iter().collect(),
            Stmt::Assign(assign) => assign.args.iter().chain([&assign.value]).collect(),
            Stmt::Write(write) => vec![&write.value],
            Stmt::If(conditional) => vec![&conditional.cond],
            Stmt::Assert(condition) => vec![condition],
            Stmt::Unreachable | Stmt::Undefined => Vec::new(),
        }
    }

    /// The blocks the statement holds.
    pub fn blocks(&self) -> Vec<&Block> {
        match self {
            Stmt::If(conditional) => vec![&conditional.then, &conditional.otherwise],
            Stmt::Let(_)
            | Stmt::LetTuple(_)
            | Stmt::Call(_)
            | Stmt::Assign(_)
            | Stmt::Write(_)
            | Stmt::Assert(_)
            | Stmt::Unreachable
            | Stmt::Undefined => Vec::new(),
        }
    }
}

/// What one encoding of an instruction does.
///
/// A function over the fields the encoding leaves to the operand, with
/// everything the encoding itself settles already evaluated.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Semantics {
    /// The encoding this was specialized for.
    pub encoding: Name,
    /// The ASL function it was specialized from.
    pub function: Name,
    /// The encoding's free fields, which are the parameters here.
    pub params: Vec<Field>,
    pub body: Block,
}

// Conversions from the ASL tree.

impl FuncName {
    /// The name a call goes by, from what the export resolved it to.
    pub fn from_resolution(resolution: &program::Resolution) -> FuncName {
        match resolution {
            program::Resolution::Plain(name) => FuncName::Plain(name.clone()),
            program::Resolution::Overloaded(overload) => {
                FuncName::overloaded(overload.name.clone(), overload.index)
            }
        }
    }

    /// Reports whether a program declares the subprogram this names.
    pub fn is_declared_in(&self, program: &program::Program) -> bool {
        let Some(members) = program.overloads(self.name()) else {
            return false;
        };
        match self {
            // A name declared more than once is always called by overload.
            FuncName::Plain(_) => members.len() == 1,
            FuncName::Overloaded(overload) => members.len() > 1 && overload.index < members.len(),
        }
    }
}

impl Effect {
    /// What a subprogram's qualifier says it may do.
    pub fn from_asl(qualifier: Option<ast::FuncQualifier>) -> Effect {
        match qualifier {
            Some(ast::FuncQualifier::Pure) => Effect::Pure,
            Some(ast::FuncQualifier::Readonly) => Effect::ReadOnly,
            Some(ast::FuncQualifier::Noreturn) => Effect::NoReturn,
            None => Effect::Unrestricted,
        }
    }
}

impl Unop {
    /// The operator here for one of ASL's.
    pub fn from_asl(op: ast::Unop) -> Unop {
        match op {
            ast::Unop::Bnot => Unop::Bnot,
            ast::Unop::Neg => Unop::Neg,
            ast::Unop::Not => Unop::Not,
        }
    }
}

impl Binop {
    /// The operator here for one of ASL's.
    ///
    /// Concatenation is [`ExprKind::Concat`] rather than an operator, since
    /// ASL spells the bitvector and string forms the same way and tells them
    /// apart by operand type.
    pub fn from_asl(op: ast::Binop) -> Result<Binop> {
        Ok(match op {
            ast::Binop::Add => Binop::Add,
            ast::Binop::Sub => Binop::Sub,
            ast::Binop::Mul => Binop::Mul,
            ast::Binop::Div => Binop::Div,
            ast::Binop::Divrm => Binop::Divrm,
            ast::Binop::Mod => Binop::Mod,
            ast::Binop::Shl => Binop::Shl,
            ast::Binop::Shr => Binop::Shr,
            ast::Binop::Pow => Binop::Pow,
            ast::Binop::And => Binop::And,
            ast::Binop::Or => Binop::Or,
            ast::Binop::Xor => Binop::Xor,
            ast::Binop::Eq => Binop::Eq,
            ast::Binop::Ne => Binop::Ne,
            ast::Binop::Lt => Binop::Lt,
            ast::Binop::Le => Binop::Le,
            ast::Binop::Gt => Binop::Gt,
            ast::Binop::Ge => Binop::Ge,
            ast::Binop::Band => Binop::Band,
            ast::Binop::Bor => Binop::Bor,
            ast::Binop::Impl => Binop::Impl,
            ast::Binop::Beq => Binop::Beq,
            // Real division and string concatenation have no counterpart
            // here, and bit clear is internal to the type checker, never
            // written in source.
            ast::Binop::BvConcat | ast::Binop::StrConcat | ast::Binop::Rdiv | ast::Binop::Bic => {
                bail!("the ASL operator {op:?} has no form in this language")
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Block, Call, Effect, Expr, Field, If, Stmt, Ty};

    /// An arm that halts is exempt: it never reaches the point of yielding.
    #[test]
    fn test_arm_yields_one_value_per_bound_name() {
        let bind = || vec![Field::new("x", Ty::Bits(1))];
        let one = || Block::yielding(vec![], vec![Expr::bits(1u32, 1).expect("fits")]);
        let err = If::new(bind(), Expr::bool(true), one(), Block::plain(vec![]))
            .expect_err("the else arm yields nothing");
        assert!(format!("{err:#}").contains("yields 0 values"), "{err:#}");
        let halts = Block::halting(vec![Stmt::Call(Call::new(
            "EndOfDecode",
            Effect::Unrestricted,
            vec![],
        ))]);
        If::new(bind(), Expr::bool(true), halts, one()).expect("a halting arm yields nothing");
    }

    /// A call the architecture declares `noreturn`.
    fn halting_call() -> Stmt {
        Stmt::Call(Call::new("EndOfInstruction", Effect::NoReturn, vec![]))
    }

    /// A block ending in a call that halts.
    fn halting_block() -> Block {
        Block::halting(vec![halting_call()])
    }

    /// A block ending undefined.
    fn undefined_block() -> Block {
        Block::halting(vec![Stmt::Undefined])
    }

    /// A conditional whose then arm halts, taking the other arm.
    fn conditional(otherwise: Block) -> If {
        If::new(vec![], Expr::bool(true), halting_block(), otherwise).expect("builds")
    }

    #[test]
    fn test_halts_on_noreturn_call() {
        assert!(halting_call().halts());
        let ordinary = Stmt::Call(Call::new("Mem", Effect::Unrestricted, vec![]));
        assert!(!ordinary.halts());
    }

    #[test]
    fn test_halts_on_conditional_without_fallthrough() {
        assert!(conditional(halting_block()).halts());
        assert!(!conditional(Block::plain(vec![])).halts());
    }

    #[test]
    fn test_halt_is_not_undefined() {
        assert!(undefined_block().is_undefined());
        assert!(!halting_block().is_undefined());
    }

    #[test]
    fn test_undefined_needs_both_arms() {
        let both = If::new(
            vec![],
            Expr::bool(true),
            undefined_block(),
            undefined_block(),
        )
        .expect("builds");
        assert!(Block::halting(vec![Stmt::If(both)]).is_undefined());
        let one =
            If::new(vec![], Expr::bool(true), undefined_block(), halting_block()).expect("builds");
        assert!(!Block::halting(vec![Stmt::If(one)]).is_undefined());
    }

    #[test]
    fn test_fallthrough_not_undefined() {
        let one = If::new(
            vec![],
            Expr::bool(true),
            undefined_block(),
            Block::plain(vec![]),
        )
        .expect("builds");
        assert!(!Block::plain(vec![Stmt::If(one)]).is_undefined());
    }
}
