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
    pub name: String,
    pub value: Expr,
}

#[derive(Debug, Clone)]
pub enum Expr {
    Var(String),
    Lit(String),
    Variant(String, String),
    Call(ExprCall),
    Struct(ExprStruct),
    Field(Box<Expr>, String),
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
