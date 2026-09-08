//! Unidirectional function AST.

use std::fmt;

use serde::{Deserialize, Serialize};

pub use crate::bi::{BitsLit, Dir};
pub use crate::source::Ident;
pub use crate::types::{Bound, Bounded, DeclEnum, DeclStruct, Field, Type, Uint};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Decl {
    Struct(DeclStruct),
    Enum(DeclEnum),
    Func(DeclFunc),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FuncParam {
    pub name: Ident,
    pub ty: Type,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeclFunc {
    pub name: Ident,
    pub params: Vec<FuncParam>,
    pub ret: Type,
    pub body: Block,
}

/// Bindings, and the value they build.
///
/// A function and a match arm both have one, so neither can be missing its
/// value or carry a binding after it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Block {
    pub lets: Vec<Let>,
    pub value: Expr,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Let {
    pub pattern: Pattern,
    pub value: Expr,
}

/// Qualified enum variant reference.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Variant {
    pub enum_name: Ident,
    pub variant: Ident,
}

impl fmt::Display for Variant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}::{}", self.enum_name, self.variant)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Pattern {
    Wildcard,
    Var(Ident),
    BitsLit(BitsLit),
    Variant(Variant),
    Struct(PatternStruct),
    Tuple(Vec<Pattern>),
}

impl Pattern {
    /// Reports whether this pattern can fail to match.
    pub fn refutable(&self) -> bool {
        match self {
            Self::Wildcard | Self::Var(_) => false,
            Self::BitsLit(_) | Self::Variant(_) => true,
            Self::Struct(s) => s.fields.iter().any(|f| f.pattern.refutable()),
            Self::Tuple(elems) => elems.iter().any(Self::refutable),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatternStruct {
    pub name: Ident,
    pub fields: Vec<PatternField>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatternField {
    pub name: Ident,
    pub pattern: Pattern,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Expr {
    Var(Ident),
    BitsLit(BitsLit),
    Variant(Variant),
    Call(ExprCall),
    Struct(ExprStruct),
    Field(Box<ExprField>),
    Match(Box<ExprMatch>),
    Tuple(Vec<Expr>),
}

impl Expr {
    /// Reports whether evaluating the expression can fail.
    pub fn is_fallible(&self) -> bool {
        match self {
            Expr::Call(_) | Expr::Match(_) => true,
            Expr::Var(_)
            | Expr::BitsLit(_)
            | Expr::Variant(_)
            | Expr::Struct(_)
            | Expr::Field(_)
            | Expr::Tuple(_) => false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExprField {
    pub expr: Expr,
    pub name: Ident,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExprMatch {
    pub scrutinee: Expr,
    pub cases: Vec<MatchCase>,
}

impl ExprMatch {
    /// Reports whether every arm can fail.
    ///
    /// Conservative: each arm is judged on its own, so arms that only
    /// together cover every value - an enum's variants in full - all count
    /// as failing. The error is one-sided, costing a catch-all nothing
    /// reaches rather than a match rustc rejects as non-exhaustive.
    pub fn refutable(&self) -> bool {
        self.cases.iter().all(|case| case.pattern.refutable())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchCase {
    pub pattern: Pattern,
    pub body: Block,
}

/// Where the mapping a call names is defined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Callee {
    /// By clauses, so bidsl writes a type standing for the mapping.
    Defined,
    /// Outside bidsl, so the call reaches it by its function name.
    Extern,
}

/// A mapping run in one direction.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExprCall {
    pub mapping: Ident,
    pub dir: Dir,
    pub callee: Callee,
    pub args: Vec<Expr>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExprStruct {
    pub name: Ident,
    pub fields: Vec<ExprStructField>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExprStructField {
    pub name: Ident,
    pub value: Expr,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Program {
    pub decls: Vec<Decl>,
}
