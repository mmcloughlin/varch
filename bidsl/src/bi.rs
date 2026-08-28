//! Bidirectional mapping AST.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub use crate::source::{FileId, Ident, LineCol, Loc, Pos, Positioned};
pub use crate::types::{Bound, Bounded, DeclEnum, DeclStruct, Field, Type, Uint};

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

    /// Reports whether the declaration is defined externally.
    pub fn is_extern(&self) -> bool {
        match self {
            Self::Struct(_) | Self::Enum(_) => false,
            Self::Mapping(m) => m.is_extern(),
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
pub type Clause = Positioned<Ends<Arm>>;

/// One end of a clause: `0b011 if rn == 0b11111`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Arm {
    pub value: Value,
    pub guard: Option<Expr>,
}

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

impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Left => "left",
            Self::Right => "right",
        })
    }
}

/// Direction of mapping execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

    /// This direction's name, abbreviated.
    pub fn abbrev(self) -> &'static str {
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
}

/// A call to another mapping: `encdec_gpr(xd)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub mapping: Ident,
    pub arg: Value,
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

/// The module name the builtins runtime is held and written under.
pub const BUILTINS_MODULE: &str = "builtins";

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
            Self::Builtins => f.write_str(BUILTINS_MODULE),
        }
    }
}

// An import (de)serializes as its bare name; `builtins` is reserved. serde's
// `from`/`into` take these owned conversions.
impl From<String> for ImportTarget {
    fn from(name: String) -> Self {
        if name == BUILTINS_MODULE {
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
