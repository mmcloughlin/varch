//! Abstract syntax tree for ASLv1.
//!
//! Mirrors the AST produced by Arm's reference implementation, which is after
//! the program is desugared and type checked.

use std::fmt::{self, Write as _};
use std::str::FromStr;

use anyhow::{Context as _, Result, bail};
use num_bigint::{BigInt, BigUint};
use num_rational::Ratio;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An ASL real, held exactly.
pub type Real = Ratio<BigInt>;

/// A name in the source.
pub type Identifier = String;

// Arbitrary-precision integers and rationals are serialized and deserialized
// using their textual representation.

/// Deserialize a primitive type from its textual representation.
fn parse_text<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: FromStr,
    T::Err: fmt::Display,
{
    let text = String::deserialize(deserializer)?;
    // Alternate form, so the cause survives into serde's error.
    text.parse()
        .map_err(|err| serde::de::Error::custom(format_args!("{err:#}")))
}

/// Serialize a primitive type to its textual representation.
fn write_text<S: Serializer, T: fmt::Display>(value: &T, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(value)
}

/// A node and the type inferred for it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Typed<T> {
    pub desc: T,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ty: Option<Ty>,
}

/// Quote character wrapping ASL bitvector and mask literals.
const QUOTE: char = '\'';

/// Parse and validate a quoted string containing only allowed characters.
fn unquote(text: &str, allowed: &str) -> Result<String> {
    let bits = text
        .strip_prefix(QUOTE)
        .and_then(|rest| rest.strip_suffix(QUOTE));
    let Some(bits) = bits else {
        bail!("literal is not quoted: {text:?}");
    };
    if let Some(c) = bits.chars().find(|c| !allowed.contains(*c)) {
        bail!("invalid character {c:?} in literal: {text:?}");
    }
    Ok(bits.to_string())
}

/// A bitvector literal.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct BitVector {
    bits: String,
}

impl BitVector {
    /// The characters a bitvector is written with.
    const CHARS: &'static str = "01";

    /// The bits, most significant first.
    pub fn bits(&self) -> &str {
        &self.bits
    }

    /// Number of bits.
    pub fn width(&self) -> usize {
        self.bits.len()
    }

    /// The unsigned numeric value of the bitvector.
    pub fn value(&self) -> BigUint {
        to_number(&self.bits, |c| c == '1')
    }
}

/// A mask, as written in a pattern.
///
/// Like a bitvector but with `x` for a bit that may take either value.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct Mask {
    pattern: String,
}

impl Mask {
    /// The characters a mask is written with, `x` meaning either value.
    const CHARS: &'static str = "01x";

    /// The mask characters, most significant first.
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// Number of bits.
    pub fn width(&self) -> usize {
        self.pattern.len()
    }

    /// The bits the mask pins, as a number: `1` where the pattern writes `0` or
    /// `1`, and `0` where it writes `x`.
    pub fn pinned(&self) -> BigUint {
        to_number(&self.pattern, |c| c != 'x')
    }

    /// Numeric value of the pinned bits.
    pub fn value(&self) -> BigUint {
        to_number(&self.pattern, |c| c == '1')
    }
}

/// The characters a predicate selects, as a number, most significant first.
fn to_number(chars: &str, selected: impl Fn(char) -> bool) -> BigUint {
    let mut value = BigUint::ZERO;
    for c in chars.chars() {
        value <<= 1;
        if selected(c) {
            value |= BigUint::ONE;
        }
    }
    value
}

/// Write a literal inside the quotes ASL writes it with.
fn write_quoted(body: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_char(QUOTE)?;
    f.write_str(body)?;
    f.write_char(QUOTE)
}

impl fmt::Display for BitVector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_quoted(&self.bits, f)
    }
}

impl fmt::Display for Mask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_quoted(&self.pattern, f)
    }
}

impl FromStr for BitVector {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        let bits = unquote(s, Self::CHARS).context("reading a bitvector literal")?;
        Ok(BitVector { bits })
    }
}

impl FromStr for Mask {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        let pattern = unquote(s, Self::CHARS).context("reading a mask literal")?;
        Ok(Mask { pattern })
    }
}

impl TryFrom<String> for BitVector {
    type Error = anyhow::Error;

    fn try_from(text: String) -> Result<Self> {
        text.parse()
    }
}

impl TryFrom<String> for Mask {
    type Error = anyhow::Error;

    fn try_from(text: String) -> Result<Self> {
        text.parse()
    }
}

impl From<BitVector> for String {
    fn from(value: BitVector) -> String {
        value.to_string()
    }
}

impl From<Mask> for String {
    fn from(value: Mask) -> String {
        value.to_string()
    }
}

/// A unary operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Unop {
    /// Boolean inversion, `!`.
    Bnot,
    /// Integer or real negation, `-`.
    Neg,
    /// Bitvector bitwise inversion, `NOT`.
    Not,
}

/// A binary operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Binop {
    And,
    Band,
    Beq,
    Bor,
    Div,
    Divrm,
    Xor,
    Eq,
    Gt,
    Ge,
    Impl,
    Lt,
    Le,
    Mod,
    Sub,
    Mul,
    Ne,
    Or,
    Add,
    Rdiv,
    Shl,
    Shr,
    Pow,
    /// Bitvector concatenation, `::`.
    BvConcat,
    /// String concatenation, also `::`, disambiguated by operand type.
    StrConcat,
    /// Bit clear, internal only, never written in source.
    Bic,
}

/// A literal value written into the source.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Literal {
    Int(#[serde(deserialize_with = "parse_text", serialize_with = "write_text")] BigInt),
    Bool(bool),
    /// A real, held exactly: `1.5` is `3/2`.
    Real(#[serde(deserialize_with = "parse_text", serialize_with = "write_text")] Real),
    BitVector(BitVector),
    String(String),
    /// An enumeration label. Written in source as a plain variable.
    Label(Identifier),
}

/// What kind of subprogram a call reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SubprogramType {
    /// Called from a statement, no return.
    Procedure,
    /// Called from an expression, returns.
    Function,
    /// Called with slice syntax to read.
    Getter,
    /// Called with slice-assignment syntax to write.
    Setter,
}

/// An expression, with its inferred type when type checking supplied one.
pub type Expr = Typed<ExprDesc>;

impl Expr {
    /// The integer value of this expression, if it is an integer literal.
    pub fn as_int(&self) -> Option<&BigInt> {
        match &self.desc {
            ExprDesc::Literal(Literal::Int(number)) => Some(number),
            _ => None,
        }
    }
}

/// An expression.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ExprDesc {
    Literal(Literal),
    Var(Identifier),
    /// Asserting type conversion, `e as ty`.
    Atc(Box<Expr>, Box<Ty>),
    Binop(Binop, Box<Expr>, Box<Expr>),
    Unop(Unop, Box<Expr>),
    Call(Call),
    Slice(Box<Expr>, Vec<Slice>),
    /// `if c then a else b`.
    Cond(Box<Expr>, Box<Expr>, Box<Expr>),
    /// An array access, `base[[index]]`.
    GetArray(Box<Expr>, Box<Expr>),
    GetField(Box<Expr>, Identifier),
    GetFields(Box<Expr>, Vec<Identifier>),
    /// Fields of a collection variable, `x.[f, ...]`. The base is a name
    /// rather than an expression because collections are storage.
    GetCollectionFields(Identifier, Vec<Identifier>),
    /// A tuple element, `e.item0`.
    GetItem(Box<Expr>, usize),
    /// A record or exception construction, `Ty { f = e, ... }`.
    Record(Box<Ty>, Vec<FieldInit>),
    Tuple(Vec<Expr>),
    /// An array initializer, `[[length]] value`.
    Array {
        length: Box<Expr>,
        value: Box<Expr>,
    },
    /// An unconstrained value, `ARBITRARY : ty`.
    Arbitrary(Box<Ty>),
    /// A pattern test, `e IN {...}`.
    Pattern(Box<Expr>, PatternMatcher),
}

/// One field of a record construction, given its value.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FieldInit {
    pub name: Identifier,
    pub value: Expr,
}

/// A call to a subprogram.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Call {
    pub name: Identifier,
    pub params: Vec<Expr>,
    pub args: Vec<Expr>,
    pub call_type: SubprogramType,
}

/// One index or range into a bitvector or array.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Slice {
    /// A single index, `[i]`.
    Single(Box<Expr>),
    /// From the second down to the first, `[hi:lo]`.
    Range(Box<Expr>, Box<Expr>),
    /// `[start +: length]`.
    Length(Box<Expr>, Box<Expr>),
    /// `[factor *: length]`.
    Star(Box<Expr>, Box<Expr>),
}

/// One alternative of a pattern.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Pattern {
    All,
    Geq(Box<Expr>),
    Leq(Box<Expr>),
    Mask(Mask),
    /// An inclusive range, lower then upper.
    Range(Box<Expr>, Box<Expr>),
    Single(Box<Expr>),
}

/// Whether a matcher is negated by a leading `!`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PatternSign {
    Positive,
    Negative,
}

/// A set of pattern alternatives, and whether the whole set is negated.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PatternMatcher {
    pub patterns: Vec<Pattern>,
    pub sign: PatternSign,
}

/// A type.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ty {
    Int(ConstraintKind),
    /// A bitvector of a width, with named bitfields.
    Bits(Box<Expr>, Vec<Bitfield>),
    Real,
    String,
    Bool,
    Enum(Vec<Identifier>),
    Tuple(Vec<Ty>),
    Array(Box<Expr>, Box<Ty>),
    Record(Vec<Field>),
    Exception(Vec<Field>),
    Collection(Vec<Field>),
    Named(Identifier),
}

impl Ty {
    /// The name a type refers to, if it refers to one.
    pub fn as_named(&self) -> Option<&Identifier> {
        match self {
            Ty::Named(name) => Some(name),
            _ => None,
        }
    }
}

/// One constraint on an integer, a value or a range.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IntConstraint {
    Exact(Box<Expr>),
    /// An inclusive range, lower then upper.
    Range(Box<Expr>, Box<Expr>),
}

/// How an integer type is constrained.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConstraintKind {
    /// The plain `integer`.
    UnConstrained,
    /// `integer {c, ...}`, the union of the constraints.
    WellConstrained(Vec<IntConstraint>),
    /// `integer {-}`, to be inferred during type checking.
    PendingConstrained,
    /// A parameterized integer, named by the parameter that bears it.
    Parameterized(Identifier),
}

/// A named slice of a bitvector type.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Bitfield {
    Simple(Identifier, Vec<Slice>),
    Nested(Identifier, Vec<Slice>, Vec<Bitfield>),
    Typed(Identifier, Vec<Slice>, Box<Ty>),
}

impl Bitfield {
    /// The name this field is declared with.
    pub fn name(&self) -> &Identifier {
        match self {
            Bitfield::Simple(name, _)
            | Bitfield::Nested(name, _, _)
            | Bitfield::Typed(name, _, _) => name,
        }
    }

    /// The bits of the enclosing type this field covers.
    pub fn slices(&self) -> &[Slice] {
        match self {
            Bitfield::Simple(_, slices)
            | Bitfield::Nested(_, slices, _)
            | Bitfield::Typed(_, slices, _) => slices,
        }
    }
}

/// A name declared with its type.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub name: Identifier,
    pub ty: Ty,
}

/// A field of a record-like type is the same shape.
pub type TypedIdentifier = Field;

/// A subprogram parameter, whose type is written only sometimes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    pub name: Identifier,
    pub ty: Option<Ty>,
}

/// The left-hand side of an assignment, likewise typed.
pub type Lexpr = Typed<LexprDesc>;

/// The left-hand side of an assignment.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LexprDesc {
    /// `-`, discarding the value.
    Discard,
    Var(Identifier),
    Slice(Box<Lexpr>, Vec<Slice>),
    SetArray(Box<Lexpr>, Box<Expr>),
    SetField(Box<Lexpr>, Identifier),
    /// `le.[f, ...]`. The field positions are filled in by type checking
    /// and empty before it.
    SetFields(Box<Lexpr>, Vec<Identifier>, Vec<FieldSlice>),
    /// Fields of a collection variable, `x.[f, ...] = e`.
    SetCollectionFields(Identifier, Vec<Identifier>, Vec<FieldSlice>),
    /// A tuple of left-hand sides, `(a, b) = ...`.
    Destructuring(Vec<Lexpr>),
}

/// Where a field sits in the bitvector it is assigned into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FieldSlice {
    pub offset: usize,
    pub width: usize,
}

/// Whether a local declaration is mutable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalDeclKeyword {
    Var,
    Let,
}

/// What a local declaration binds.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalDeclItem {
    Var(Identifier),
    /// A tuple of names, `let (x, y) = ...`, at least two.
    Tuple(Vec<Identifier>),
}

impl LocalDeclItem {
    /// The names it binds, in the order they are written.
    pub fn names(&self) -> impl Iterator<Item = &Identifier> {
        match self {
            LocalDeclItem::Var(name) => std::slice::from_ref(name).iter(),
            LocalDeclItem::Tuple(names) => names.iter(),
        }
    }
}

/// The direction of a `for` loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ForDirection {
    Up,
    Down,
}

/// A statement.
///
/// A statement list is not a list here but a tree of [`Stmt::Seq`] pairs,
/// so `a; b; c` is `Seq(Seq(a, b), c)` and an empty list is
/// [`Stmt::Pass`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Stmt {
    Pass,
    Seq(Box<Stmt>, Box<Stmt>),
    Decl(LocalDeclKeyword, LocalDeclItem, Option<Ty>, Option<Expr>),
    Assign(Box<Lexpr>, Box<Expr>),
    Call(Call),
    Return(Option<Box<Expr>>),
    /// `if c then s1 else s2`. A missing else is [`Stmt::Pass`].
    Cond(Box<Expr>, Box<Stmt>, Box<Stmt>),
    Assert(Box<Expr>),
    For {
        index_name: Identifier,
        start: Box<Expr>,
        dir: ForDirection,
        end: Box<Expr>,
        body: Box<Stmt>,
        limit: Option<Box<Expr>>,
    },
    While(Box<Expr>, Option<Box<Expr>>, Box<Stmt>),
    Repeat(Box<Stmt>, Box<Expr>, Option<Box<Expr>>),
    /// `throw e`. The name of the thrown type is filled in by type checking.
    Throw(Box<Expr>, Option<Identifier>),
    /// `try s catch ... otherwise ...`, the otherwise optional.
    Try(Box<Stmt>, Vec<Catcher>, Option<Box<Stmt>>),
    Print {
        args: Vec<Expr>,
        newline: bool,
        debug: bool,
    },
    Unreachable,
    Pragma(Identifier, Vec<Expr>),
}

/// One arm of a `try`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Catcher {
    /// The name the caught exception is bound to, when it is bound.
    pub name: Option<Identifier>,
    /// The name of the type this arm catches.
    pub ty: Identifier,
    pub handler: Stmt,
}

/// Purity qualifier on a subprogram.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FuncQualifier {
    Pure,
    Readonly,
    Noreturn,
}

/// Whether a subprogram can be, or does, override another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OverrideInfo {
    Impdef,
    Implementation,
}

/// The body of a subprogram.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum SubprogramBody {
    /// A folded statement tree, written in ASL.
    Asl(Box<Stmt>),
    /// A native primitive with no ASL body and no source form.
    Primitive { side_effecting: bool },
}

/// A subprogram: a function, procedure, getter or setter.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Func {
    pub name: Identifier,
    pub parameters: Vec<Parameter>,
    pub args: Vec<TypedIdentifier>,
    pub body: SubprogramBody,
    pub return_type: Option<Ty>,
    pub subprogram_type: SubprogramType,
    pub recurse_limit: Option<Expr>,
    pub qualifier: Option<FuncQualifier>,
    pub override_info: Option<OverrideInfo>,
}

impl Func {
    /// The argument of the given name.
    pub fn arg(&self, name: &str) -> Option<&TypedIdentifier> {
        self.args.iter().find(|arg| arg.name == name)
    }
}

/// The keyword of a global storage declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GlobalDeclKeyword {
    Constant,
    Config,
    Let,
    Var,
}

/// A global storage declaration.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GlobalDecl {
    pub keyword: GlobalDeclKeyword,
    pub name: Identifier,
    pub ty: Option<Ty>,
    pub initial_value: Option<Expr>,
}

/// A top-level declaration.
///
/// Type checking discards pragmas, so [`Decl::Pragma`] appears only in an
/// untyped tree.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Decl {
    Func(Func),
    GlobalStorage(GlobalDecl),
    /// `type X of ty;`.
    TypeDecl(Identifier, Ty),
    Pragma(Identifier, Vec<Expr>),
}

#[cfg(test)]
mod tests {
    use super::{BitVector, Mask};

    #[test]
    fn test_reads_a_quoted_literal() {
        assert_eq!(
            "'0101'".parse::<BitVector>().expect("parses").bits(),
            "0101"
        );
        assert_eq!("'01x'".parse::<Mask>().expect("parses").pattern(), "01x");
    }

    #[test]
    fn test_writes_a_literal_back_as_it_was_read() {
        for text in ["'0101'", "''"] {
            let parsed: BitVector = text.parse().expect("parses");
            assert_eq!(parsed.to_string(), text);
        }
    }

    #[test]
    fn test_rejects_a_literal_that_is_not_bits() {
        for (text, wanted) in [
            ("'01201'", "invalid character '2'"),
            ("0101", "not quoted"),
            ("'01x'", "invalid character 'x'"),
        ] {
            let err = text
                .parse::<BitVector>()
                .expect_err("a bad literal is rejected");
            assert!(
                format!("{err:#}").contains(wanted),
                "expected {wanted:?}, got: {err:#}"
            );
        }
    }
}
