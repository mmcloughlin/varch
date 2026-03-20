//! Bidirectional mapping AST.

use serde::{Deserialize, Serialize};

pub use crate::types::{DeclEnum, DeclStruct, Field, Type};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Decl {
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Stmt {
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Expr {
    Var(String),
    Lit(String),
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Value {
    Var(String),
    Lit(String),
    Variant(Variant),
    Struct(ValueStruct),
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum FieldValue {
    /// Variable reference: `field: var_name`
    Var(String),
    /// Enum variant: `field: EnumName::Variant`
    Variant(Variant),
    /// Default expression: `field: default(expr)`
    Default(Expr),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Program {
    pub decls: Vec<Decl>,
}

impl Program {
    /// Deserialize a program from a JSON string.
    ///
    /// # Errors
    ///
    /// Returns a `serde_json::Error` if deserialization fails.
    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }

    /// Serialize a program to a JSON string.
    ///
    /// # Errors
    ///
    /// Returns a `serde_json::Error` if serialization fails.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}
