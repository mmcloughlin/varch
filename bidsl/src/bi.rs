//! Bidirectional mapping AST.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub use crate::types::{DeclEnum, DeclStruct, Field, Type};

/// A line and column position in source text (1-based).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

/// A node annotated with its source position.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Positioned<T> {
    #[serde(skip)]
    pub pos: Pos,
    #[serde(flatten)]
    pub x: T,
}

impl<T> Positioned<T> {
    pub fn new(pos: Pos, x: T) -> Self {
        Self { pos, x }
    }
}

impl<T> From<T> for Positioned<T> {
    fn from(x: T) -> Self {
        Self {
            pos: Pos::default(),
            x,
        }
    }
}

impl<T: PartialEq> PartialEq for Positioned<T> {
    fn eq(&self, other: &Self) -> bool {
        self.x == other.x
    }
}

pub type Decl = Positioned<DeclKind>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DeclKind {
    Struct(DeclStruct),
    Enum(DeclEnum),
    Mapping(DeclMapping),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MappingParam {
    pub name: String,
    pub ty: Type,
}

/// Context parameter declaration for a mapping.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CtxParam {
    pub dir: Option<Dir>,
    pub name: String,
    pub ty: Type,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeclMapping {
    pub name: String,
    pub left: MappingParam,
    pub right: MappingParam,
    pub context: Vec<CtxParam>,
    pub body: Vec<Stmt>,
}

pub type Stmt = Positioned<StmtKind>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StmtKind {
    Assign(StmtAssign),
    Call(StmtCall),
    Match(StmtMatch),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StmtAssign {
    pub left: Value,
    pub right: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StmtCall {
    pub left: Value,
    pub func: String,
    pub context: Vec<Ctx>,
    pub right: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StmtMatch {
    pub left: Value,
    pub right: Value,
    pub cases: Vec<MatchCase>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchCase {
    pub left: MatchArm,
    pub right: MatchArm,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchArm {
    pub value: Value,
    pub guard: Option<Expr>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Dir {
    Forward,
    Backward,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ctx {
    pub dir: Option<Dir>,
    pub name: String,
    pub value: Expr,
}

/// Qualified enum variant reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Variant {
    pub enum_name: String,
    pub variant: String,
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
    Var(String),
    BitsLit(BitsLit),
    Variant(Variant),
    Binary(Box<ExprBinary>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BinOp {
    Eq,
    Ne,
    Or,
    And,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExprBinary {
    pub op: BinOp,
    pub left: Expr,
    pub right: Expr,
}

pub type Value = Positioned<ValueKind>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ValueKind {
    Var(String),
    BitsLit(BitsLit),
    Variant(Variant),
    Struct(ValueStruct),
    Tuple(Vec<Value>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValueStruct {
    pub name: String,
    pub fields: Vec<ValueField>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValueField {
    pub name: String,
    pub value: Option<FieldValue>,
}

pub type FieldValue = Positioned<FieldValueKind>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum FieldValueKind {
    /// Variable reference: `field: var_name`
    Var(String),
    /// Enum variant: `field: EnumName::Variant`
    Variant(Variant),
    /// Default expression: `field: default(expr)`
    Default(Expr),
}

/// An `import <name>;` directive at the head of a [`File`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Import {
    #[serde(skip)]
    pub pos: Pos,
    pub target: ImportTarget,
}

impl PartialEq for Import {
    fn eq(&self, other: &Self) -> bool {
        self.target == other.target
    }
}

/// What an import brings into scope: a crate-local module or the builtins runtime.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum ImportTarget {
    /// A crate-local module named in the source, e.g. `import operands;`.
    Module(String),
    /// The builtins runtime, reserved as `import builtins;`.
    Builtins,
}

/// The reserved import name selecting the builtins runtime.
const BUILTINS_IMPORT: &str = "builtins";

impl ImportTarget {
    /// Reports whether this import brings in the builtins runtime.
    pub fn is_builtins(&self) -> bool {
        matches!(self, Self::Builtins)
    }
}

impl fmt::Display for ImportTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Module(name) => f.write_str(name),
            Self::Builtins => f.write_str(BUILTINS_IMPORT),
        }
    }
}

// An import (de)serializes as its bare name; `builtins` is reserved. serde's
// `from`/`into` take these owned conversions.
impl From<String> for ImportTarget {
    fn from(name: String) -> Self {
        if name == BUILTINS_IMPORT {
            Self::Builtins
        } else {
            Self::Module(name)
        }
    }
}

impl From<ImportTarget> for String {
    fn from(target: ImportTarget) -> Self {
        target.to_string()
    }
}

/// A single source file's imports and declarations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct File {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<Import>,
    pub decls: Vec<Decl>,
}

impl File {
    /// Reports whether any import brings in the builtins runtime.
    pub fn imports_builtins(&self) -> bool {
        self.imports
            .iter()
            .any(|import| import.target.is_builtins())
    }
}
