//! A syntax tree for RFC 9669's pseudocode notation.
//!
//! RFC 9669 Section 7.2.1 defines a registration's description as a
//! "Description of what the instruction does, typically in pseudocode", such
//! as `dst += imm`.

mod parse;
mod print;

use std::str::FromStr;

use anyhow::{Result, bail};
use strum::{Display, EnumString};

/// An instruction's description in the registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Description {
    /// A statement in RFC 9669's pseudocode.
    Statement(Stmt),
    /// A note in English, which names no field.
    Note(Note),
}

/// A note in English the registry writes in place of a statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    /// The pseudo instruction carrying a wide instruction's second immediate:
    /// `(additional immediate value)`.
    AdditionalImmediate,
    /// A legacy packet access instruction:
    /// `(deprecated, implementation-specific)`.
    Deprecated,
    /// A helper function call by static ID: `call helper function by static ID`.
    CallHelperByStaticId,
    /// A helper function call by BTF ID: `call helper function by BTF ID`.
    CallHelperByBtfId,
}

impl Note {
    /// The note as the registry writes it.
    pub fn text(self) -> &'static str {
        match self {
            Note::AdditionalImmediate => "(additional immediate value)",
            Note::Deprecated => "(deprecated, implementation-specific)",
            Note::CallHelperByStaticId => "call helper function by static ID",
            Note::CallHelperByBtfId => "call helper function by BTF ID",
        }
    }
}

impl FromStr for Note {
    type Err = anyhow::Error;

    fn from_str(text: &str) -> Result<Self> {
        Ok(match text {
            "(additional immediate value)" => Note::AdditionalImmediate,
            "(deprecated, implementation-specific)" => Note::Deprecated,
            "call helper function by static ID" => Note::CallHelperByStaticId,
            "call helper function by BTF ID" => Note::CallHelperByBtfId,
            _ => bail!("unknown note {text:?}"),
        })
    }
}

/// A statement: `dst += imm`, `goto +offset`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    Assign(StmtAssign),
    Branch(StmtBranch),
    /// An unconditional jump: `goto +offset`.
    Goto(Field),
    /// A call to a program-local function: `call PC += imm`.
    Call(Expr),
    /// A return to the caller: `return`.
    Return,
}

impl Stmt {
    /// The fields the statement names, in the order it first names them.
    pub fn fields(&self) -> Vec<Field> {
        let uses = match self {
            Stmt::Assign(assign) => [assign.place.field_uses(), assign.value.field_uses()].concat(),
            Stmt::Branch(branch) => [branch.cond.field_uses(), vec![branch.target]].concat(),
            Stmt::Goto(target) => vec![*target],
            Stmt::Call(target) => target.field_uses(),
            Stmt::Return => Vec::new(),
        };
        let mut fields = Vec::new();
        for field in uses {
            if !fields.contains(&field) {
                fields.push(field);
            }
        }
        fields
    }
}

/// An assignment: `dst += imm`, `lock *(u32 *)(dst + offset) += src`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StmtAssign {
    pub atomicity: Atomicity,
    pub place: Place,
    pub op: AssignOp,
    pub value: Expr,
}

/// Whether an assignment carries the `lock` prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Atomicity {
    Plain,
    Atomic,
}

/// A conditional jump: `if dst == imm goto +offset`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StmtBranch {
    pub cond: Expr,
    pub target: Field,
}

/// What an assignment writes: `dst`, `r0`, `*(u32 *)(dst + offset)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Field(Field),
    /// A name: `r0`.
    Ident(String),
    /// The memory an address points to.
    Deref(Box<Expr>),
}

impl Place {
    /// Every field the place names, left to right, repeats included.
    fn field_uses(&self) -> Vec<Field> {
        match self {
            Place::Field(field) => vec![*field],
            Place::Ident(_) => Vec::new(),
            Place::Deref(expr) => expr.field_uses(),
        }
    }
}

/// An expression: `dst + src`, `(u32)dst`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Field(Field),
    /// A name: `next_imm`, `r0`.
    Ident(String),
    /// An integer literal: `32`.
    Lit(u64),
    Unary(ExprUnary),
    Binary(ExprBinary),
    Cast(ExprCast),
    Call(ExprCall),
    Conditional(ExprConditional),
}

impl Expr {
    /// Every field the expression names, left to right, repeats included.
    fn field_uses(&self) -> Vec<Field> {
        match self {
            Expr::Field(field) => vec![*field],
            Expr::Ident(_) | Expr::Lit(_) => Vec::new(),
            Expr::Unary(unary) => unary.expr.field_uses(),
            Expr::Binary(binary) => [binary.left.field_uses(), binary.right.field_uses()].concat(),
            Expr::Cast(cast) => cast.expr.field_uses(),
            Expr::Call(call) => call.args.iter().flat_map(Expr::field_uses).collect(),
            Expr::Conditional(conditional) => [
                conditional.cond.field_uses(),
                conditional.then_branch.field_uses(),
                conditional.else_branch.field_uses(),
            ]
            .concat(),
        }
    }
}

/// A unary operation: `-dst`, `*(u16 *)(src + offset)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprUnary {
    pub op: UnOp,
    pub expr: Box<Expr>,
}

/// A binary operation: `dst + src`, `dst s< imm`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprBinary {
    pub op: BinOp,
    pub left: Box<Expr>,
    pub right: Box<Expr>,
}

/// A cast expression: `(u32)dst`, `(u32 *)(dst + offset)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprCast {
    pub ty: Type,
    pub expr: Box<Expr>,
}

/// A function call expression: `htole16(dst)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprCall {
    pub func: String,
    pub args: Vec<Expr>,
}

/// A conditional expression: `(src != 0) ? (dst / src) : 0`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprConditional {
    pub cond: Box<Expr>,
    pub then_branch: Box<Expr>,
    pub else_branch: Box<Expr>,
}

/// A type: `u32`, `u32 *`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    Int(IntType),
    Pointer(IntType),
}

/// An instruction field, by the name the pseudocode gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumString, Display)]
#[strum(serialize_all = "snake_case")]
pub enum Field {
    Dst,
    Src,
    Offset,
    Imm,
}

/// An integer type: `u8`, `s64`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumString, Display)]
#[strum(serialize_all = "lowercase")]
pub enum IntType {
    U8,
    U16,
    U32,
    U64,
    S8,
    S16,
    S32,
    S64,
}

/// A unary operator: `-`, `*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Deref,
}

impl UnOp {
    /// The operator as the pseudocode writes it.
    pub fn token(self) -> &'static str {
        match self {
            UnOp::Neg => "-",
            UnOp::Deref => "*",
        }
    }
}

/// A binary operator: `+`, `s<`.
///
/// The `s` forms are the signed ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Sdiv,
    Mod,
    Smod,
    Lsh,
    Rsh,
    Arsh,
    Or,
    And,
    Xor,
    Eq,
    Ne,
    Gt,
    Ge,
    Lt,
    Le,
    Sgt,
    Sge,
    Slt,
    Sle,
}

impl BinOp {
    /// The operator as the pseudocode writes it.
    pub fn token(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Sdiv => "s/",
            BinOp::Mod => "%",
            BinOp::Smod => "s%",
            BinOp::Lsh => "<<",
            BinOp::Rsh => ">>",
            BinOp::Arsh => "s>>",
            BinOp::Or => "|",
            BinOp::And => "&",
            BinOp::Xor => "^",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Sgt => "s>",
            BinOp::Sge => "s>=",
            BinOp::Slt => "s<",
            BinOp::Sle => "s<=",
        }
    }
}

impl FromStr for BinOp {
    type Err = anyhow::Error;

    fn from_str(token: &str) -> Result<Self> {
        Ok(match token {
            "+" => BinOp::Add,
            "-" => BinOp::Sub,
            "*" => BinOp::Mul,
            "/" => BinOp::Div,
            "s/" => BinOp::Sdiv,
            "%" => BinOp::Mod,
            "s%" => BinOp::Smod,
            "<<" => BinOp::Lsh,
            ">>" => BinOp::Rsh,
            "s>>" => BinOp::Arsh,
            "|" => BinOp::Or,
            "&" => BinOp::And,
            "^" => BinOp::Xor,
            "==" => BinOp::Eq,
            "!=" => BinOp::Ne,
            ">" => BinOp::Gt,
            ">=" => BinOp::Ge,
            "<" => BinOp::Lt,
            "<=" => BinOp::Le,
            "s>" => BinOp::Sgt,
            "s>=" => BinOp::Sge,
            "s<" => BinOp::Slt,
            "s<=" => BinOp::Sle,
            _ => bail!("unknown binary operator {token:?}"),
        })
    }
}

/// An assignment operator: `=`, `+=`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOp {
    Set,
    Add,
    Sub,
    Mul,
    Or,
    And,
    Xor,
    Lsh,
    Rsh,
    Arsh,
}

impl AssignOp {
    /// The operator as the pseudocode writes it.
    pub fn token(self) -> &'static str {
        match self {
            AssignOp::Set => "=",
            AssignOp::Add => "+=",
            AssignOp::Sub => "-=",
            AssignOp::Mul => "*=",
            AssignOp::Or => "|=",
            AssignOp::And => "&=",
            AssignOp::Xor => "^=",
            AssignOp::Lsh => "<<=",
            AssignOp::Rsh => ">>=",
            AssignOp::Arsh => "s>>=",
        }
    }
}

impl FromStr for AssignOp {
    type Err = anyhow::Error;

    fn from_str(token: &str) -> Result<Self> {
        Ok(match token {
            "=" => AssignOp::Set,
            "+=" => AssignOp::Add,
            "-=" => AssignOp::Sub,
            "*=" => AssignOp::Mul,
            "|=" => AssignOp::Or,
            "&=" => AssignOp::And,
            "^=" => AssignOp::Xor,
            "<<=" => AssignOp::Lsh,
            ">>=" => AssignOp::Rsh,
            "s>>=" => AssignOp::Arsh,
            _ => bail!("unknown assignment operator {token:?}"),
        })
    }
}
