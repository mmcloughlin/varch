//! Unidirectional function AST.

pub use crate::types::{DeclEnum, DeclStruct, Field, Type};

pub enum Decl {
    Struct(DeclStruct),
    Enum(DeclEnum),
    Func(DeclFunc),
}

pub struct FuncParam {
    pub name: String,
    pub ty: Type,
}

pub struct DeclFunc {
    pub name: String,
    pub params: Vec<FuncParam>,
    pub ret: Type,
    pub body: Vec<Stmt>,
}

pub enum Stmt {
    Let(StmtLet),
    Return(Expr),
}

pub struct StmtLet {
    pub name: String,
    pub value: Expr,
}

pub enum Expr {
    Var(String),
    Lit(String),
    Variant(String, String),
    Call(ExprCall),
    Struct(ExprStruct),
    Field(Box<Expr>, String),
}

pub struct ExprCall {
    pub func: String,
    pub args: Vec<Expr>,
}

pub struct ExprStruct {
    pub name: String,
    pub fields: Vec<ExprField>,
}

pub struct ExprField {
    pub name: String,
    pub value: Expr,
}

pub struct Program {
    pub decls: Vec<Decl>,
}
