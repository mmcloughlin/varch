//! Unidirectional function AST.

pub use crate::types::{DeclEnum, DeclStruct, Field, Type};

#[derive(Debug, Clone)]
pub enum Decl {
    Struct(DeclStruct),
    Enum(DeclEnum),
    Func(DeclFunc),
}

#[derive(Debug, Clone)]
pub struct FuncParam {
    pub name: String,
    pub ty: Type,
}

#[derive(Debug, Clone)]
pub struct DeclFunc {
    pub name: String,
    pub params: Vec<FuncParam>,
    pub ret: Type,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Let(StmtLet),
    Return(Expr),
}

#[derive(Debug, Clone)]
pub struct StmtLet {
    pub pattern: Pattern,
    pub value: Expr,
}

#[derive(Debug, Clone)]
pub enum Pattern {
    Wildcard,
    Var(String),
    Lit(String),
    Variant(String, String),
    Struct(PatternStruct),
}

#[derive(Debug, Clone)]
pub struct PatternStruct {
    pub name: String,
    pub fields: Vec<PatternField>,
}

#[derive(Debug, Clone)]
pub struct PatternField {
    pub name: String,
    pub pattern: Pattern,
}

#[derive(Debug, Clone)]
pub enum Expr {
    Var(String),
    Lit(String),
    Variant(String, String),
    Call(ExprCall),
    Struct(ExprStruct),
    Field(Box<Expr>, String),
    Binary(Box<ExprBinary>),
    Match(Box<ExprMatch>),
}

#[derive(Debug, Clone)]
pub struct ExprMatch {
    pub scrutinee: Box<Expr>,
    pub cases: Vec<MatchCase>,
}

#[derive(Debug, Clone)]
pub struct MatchCase {
    pub pattern: Pattern,
    pub guard: Option<Expr>,
    pub body: Expr,
}

#[derive(Debug, Clone, Copy)]
pub enum BinOp {
    Eq,
    Ne,
    Or,
    And,
}

#[derive(Debug, Clone)]
pub struct ExprBinary {
    pub op: BinOp,
    pub left: Box<Expr>,
    pub right: Box<Expr>,
}

#[derive(Debug, Clone)]
pub struct ExprCall {
    pub func: String,
    pub args: Vec<Expr>,
}

#[derive(Debug, Clone)]
pub struct ExprStruct {
    pub name: String,
    pub fields: Vec<ExprField>,
}

#[derive(Debug, Clone)]
pub struct ExprField {
    pub name: String,
    pub value: Expr,
}

#[derive(Debug, Clone)]
pub struct Program {
    pub decls: Vec<Decl>,
}
