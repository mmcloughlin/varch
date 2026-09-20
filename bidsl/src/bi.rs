//! Bidirectional mapping AST.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub use crate::source::{FileId, Ident, LineCol, Loc, Pos, Positioned};
pub use crate::types::{BackingType, DeclEnum, DeclStruct, Field, Int, Progression, Type};

pub type Decl = Positioned<DeclKind>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DeclKind {
    Struct(DeclStruct),
    Enum(DeclEnum),
    Mapping(DeclMapping),
}

impl DeclKind {
    /// The name this declaration binds.
    pub fn name(&self) -> &Ident {
        match self {
            Self::Struct(DeclStruct { name, .. })
            | Self::Enum(DeclEnum { name, .. })
            | Self::Mapping(DeclMapping { name, .. }) => name,
        }
    }

    /// Reports whether the declaration binds a type.
    pub fn is_type(&self) -> bool {
        match self {
            Self::Struct(_) | Self::Enum(_) => true,
            Self::Mapping(_) => false,
        }
    }

    /// Reports whether the declaration is defined externally.
    pub fn is_extern(&self) -> bool {
        match self {
            Self::Struct(_) | Self::Enum(_) => false,
            Self::Mapping(m) => m.is_extern(),
        }
    }

    /// The mapping this explicitly defines.
    ///
    /// Returns `None` for external mappings, or any other kind of declaration.
    pub fn defined_mapping(&self) -> Option<&DeclMapping> {
        match self {
            Self::Mapping(m) if !m.is_extern() => Some(m),
            Self::Struct(_) | Self::Enum(_) | Self::Mapping(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MappingParam {
    pub name: Ident,
    pub ty: Type,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeclMapping {
    pub name: Ident,
    #[serde(flatten)]
    pub params: Ends<MappingParam>,
    pub definition: Definition,
}

/// A mapping's definition: a body of clauses, or `extern`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Definition {
    /// The clauses of the mapping, tried in order.
    Clauses(Vec<Clause>),
    /// Defined externally, so nothing is emitted for it.
    Extern,
}

impl DeclMapping {
    /// The clauses of the mapping, none for an external one.
    pub fn clauses(&self) -> &[Clause] {
        match &self.definition {
            Definition::Clauses(clauses) => clauses,
            Definition::Extern => &[],
        }
    }

    pub fn is_extern(&self) -> bool {
        match self.definition {
            Definition::Clauses(_) => false,
            Definition::Extern => true,
        }
    }
}

/// One clause of a mapping: `Gpr { index: r } <-> r`.
pub type Clause = Positioned<Ends<Value>>;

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

    /// The end this direction writes.
    pub fn output(self) -> Side {
        match self {
            Self::Forward => Side::Right,
            Self::Backward => Side::Left,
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

/// A `T` for each direction of a mapping.
#[derive(Debug)]
pub struct Directions<T> {
    pub forward: T,
    pub backward: T,
}

/// Qualified enum variant reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Variant {
    pub enum_name: Ident,
    pub variant: Ident,
}

impl fmt::Display for Variant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}::{}", self.enum_name, self.variant)
    }
}

/// A bit-pattern literal, e.g. `0b00101`: a value of a fixed bit width.
#[derive(Debug, Clone, PartialEq)]
pub struct BitsLit {
    value: u32,
    width: usize,
}

impl BitsLit {
    pub fn value(&self) -> u32 {
        self.value
    }

    pub fn width(&self) -> usize {
        self.width
    }
}

impl fmt::Display for BitsLit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0b{:0width$b}", self.value, width = self.width)
    }
}

impl FromStr for BitsLit {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let digits = s
            .strip_prefix("0b")
            .ok_or_else(|| format!("bits literal `{s}` lacks a 0b prefix"))?;
        let value =
            u32::from_str_radix(digits, 2).map_err(|e| format!("bits literal `{s}`: {e}"))?;
        Ok(Self {
            value,
            width: digits.len(),
        })
    }
}

impl Serialize for BitsLit {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for BitsLit {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

pub type Expr = Positioned<ExprKind>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ExprKind {
    Var(Ident),
    BitsLit(BitsLit),
    Variant(Variant),
}

impl fmt::Display for ExprKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Var(name) => write!(f, "{name}"),
            Self::BitsLit(lit) => write!(f, "{lit}"),
            Self::Variant(v) => write!(f, "{v}"),
        }
    }
}

pub type Value = Positioned<ValueKind>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ValueKind {
    /// A variable: `amount`.
    Var(Ident),
    /// A bit-pattern literal: `0b11111`.
    BitsLit(BitsLit),
    /// An enum variant: `ShiftType::Lsl`.
    Variant(Variant),
    /// A struct value: `Gpr { index: r }`.
    Struct(ValueStruct),
    /// A tuple value: `(imm, reg)`.
    Tuple(Vec<Value>),
    /// A defaulted position: `default(0b11111)`.
    ///
    /// Builds the expression, reads any value.
    Default(Expr),
    /// A call to another mapping: `encdec_gpr(xd)`.
    Call(Box<Call>),
    /// Arithmetic on a value: `pimm / 8`.
    Arith(Box<Arith>),
}

impl ValueKind {
    /// Reports whether a call or arithmetic runs here.
    pub fn runs_mapping(&self) -> bool {
        matches!(self, Self::Call(_) | Self::Arith(_))
    }
}

/// A call to another mapping: `encdec_gpr(xd)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub mapping: Ident,
    pub arg: Value,
}

/// Arithmetic relating a value to the number representing it: `pimm / 8`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Arith {
    pub arg: Value,
    pub ops: Vec<ArithOp>,
}

/// One operation of an arithmetic chain: `- 1024`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArithOp {
    pub operator: Operator,
    pub operand: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operator {
    Div,
    Sub,
    Mul,
    Add,
}

impl fmt::Display for Operator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Div => "/",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Add => "+",
        })
    }
}

/// A struct value: `Gpr { index: r }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValueStruct {
    pub name: Ident,
    pub fields: Vec<ValueField>,
}

/// One field of a struct value: `index: r`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValueField {
    pub name: Ident,
    /// Absent under the field shorthand `Gpr { index }`, which names the
    /// field alone.
    pub value: Option<Value>,
}

impl ValueField {
    /// The value this field carries.
    pub fn to_value(&self) -> Value {
        self.value
            .clone()
            .unwrap_or_else(|| Positioned::new(self.name.pos(), ValueKind::Var(self.name.clone())))
    }
}

/// The module backed by the `prim` crate.
pub const PRIM_MODULE: &str = "prim";

/// A single source file's declarations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct File {
    pub decls: Vec<Decl>,
}

impl File {
    /// The declaration binding `name`.
    pub fn decl(&self, name: &str) -> Option<&DeclKind> {
        self.decls
            .iter()
            .map(|decl| &decl.x)
            .find(|decl| decl.name().as_str() == name)
    }

    /// The mappings the file explicitly defines.
    ///
    /// Excludes external mappings.
    pub fn defined_mappings(&self) -> impl Iterator<Item = &DeclMapping> {
        self.decls
            .iter()
            .filter_map(|decl| decl.x.defined_mapping())
    }
}
