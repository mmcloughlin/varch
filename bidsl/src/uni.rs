//! Unidirectional function AST.

use serde::{Deserialize, Serialize};

pub use crate::types::{DeclEnum, DeclStruct, Field, Type};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Decl {
    Struct(DeclStruct),
    Enum(DeclEnum),
    Func(DeclFunc),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FuncParam {
    pub name: String,
    pub ty: Type,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeclFunc {
    pub name: String,
    pub params: Vec<FuncParam>,
    pub ret: Type,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Stmt {
    Let(StmtLet),
    Return(Expr),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StmtLet {
    pub pattern: Pattern,
    pub value: Expr,
}

/// Qualified enum variant reference.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Variant {
    pub enum_name: String,
    pub variant: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Pattern {
    Wildcard,
    Var(String),
    /// A bit-pattern literal denoting a `bits(N)` value, e.g. `0b00101`.
    BitsLit(String),
    Variant(Variant),
    Struct(PatternStruct),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatternStruct {
    pub name: String,
    pub fields: Vec<PatternField>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatternField {
    pub name: String,
    pub pattern: Pattern,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Expr {
    Var(String),
    /// A bit-pattern literal denoting a `bits(N)` value, e.g. `0b00101`.
    BitsLit(String),
    Variant(Variant),
    Call(ExprCall),
    Struct(ExprStruct),
    Field(Box<ExprField>),
    Binary(Box<ExprBinary>),
    Match(Box<ExprMatch>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExprField {
    pub expr: Expr,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExprMatch {
    pub scrutinee: Expr,
    pub cases: Vec<MatchCase>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchCase {
    pub pattern: Pattern,
    pub guard: Option<Expr>,
    pub body: Expr,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BinOp {
    Eq,
    Ne,
    Or,
    And,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExprBinary {
    pub op: BinOp,
    pub left: Expr,
    pub right: Expr,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExprCall {
    pub func: String,
    pub args: Vec<Expr>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExprStruct {
    pub name: String,
    pub fields: Vec<ExprStructField>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExprStructField {
    pub name: String,
    pub value: Expr,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Program {
    pub decls: Vec<Decl>,
}
