//! A syntax tree for generating Verus source.
//!
//! The nodes cover only what emitting instruction semantics needs.

mod print;

use num_bigint::BigInt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub doc: Vec<String>,
    /// Modules declared ahead of the `verus!` block.
    pub mods: Vec<String>,
    /// Paths imported ahead of the `verus!` block.
    pub uses: Vec<Use>,
    pub items: Vec<Item>,
}

/// A path a file imports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    pub path: String,
    /// Whether the import is only required by ghost code.
    pub ghost: bool,
}

/// An item inside a `verus!` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Enum(ItemEnum),
    Fn(ItemFn),
}

/// An enum definition: `ghost enum ShiftType { Lsl, Lsr }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemEnum {
    pub doc: Vec<String>,
    pub ident: String,
    pub variants: Vec<String>,
}

/// A specification function: `spec fn f(x: int) -> int { ... }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemFn {
    pub doc: Vec<String>,
    pub ident: String,
    pub inputs: Vec<FnArg>,
    pub output: Type,
    pub body: Block,
}

/// An argument in a function signature: `x: int`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnArg {
    pub ident: String,
    pub ty: Type,
}

/// A type: `int`, `Bits<32>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    Int,
    Nat,
    Bool,
    Path(Path),
    /// The type Rust infers from the position: `_`.
    Infer,
}

/// What a binding binds: `x`, `_`, `(a, b)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pat {
    Ident(String),
    Wild,
    Tuple(Vec<Pat>),
}

/// A path: `divrm`, `ShiftType::Lsl`, `Bits::<32>::new`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Path {
    pub segments: Vec<PathSegment>,
}

/// A path segment with its const generic arguments: `Bits<32>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathSegment {
    pub ident: String,
    pub generics: Vec<u64>,
}

/// A braced block: bindings, then the value the block takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub locals: Vec<Local>,
    pub tail: Box<Expr>,
}

/// A local `let` binding: `let x = a.uint();`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Local {
    pub pat: Pat,
    pub value: Expr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Lit(Lit),
    Path(Path),
    Call(ExprCall),
    MethodCall(ExprMethodCall),
    Field(ExprField),
    Unary(ExprUnary),
    Binary(ExprBinary),
    Cast(ExprCast),
    If(ExprIf),
    /// A tuple expression: `(a, b)`.
    Tuple(Vec<Expr>),
    Struct(ExprStruct),
    Asserted(ExprAsserted),
    /// A value nothing constrains: `arbitrary::<int>()`.
    Arbitrary(Type),
}

/// A literal: `1`, `true`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lit {
    Int(LitInt),
    Bool(bool),
}

/// An integer literal: `1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LitInt {
    pub value: BigInt,
}

/// A function call expression: `invoke(a, b)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprCall {
    pub func: Path,
    pub args: Vec<Expr>,
}

/// A method call expression: `x.foo::<32>(a, b)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprMethodCall {
    pub receiver: Box<Expr>,
    pub method: String,
    pub generics: Vec<u64>,
    pub args: Vec<Expr>,
}

/// Access of a named struct field: `obj.k`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprField {
    pub base: Box<Expr>,
    pub member: String,
}

/// A unary operation: `!x`, `-x`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprUnary {
    pub op: UnOp,
    pub expr: Box<Expr>,
}

/// A binary operation: `a + b`, `a ==> b`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprBinary {
    pub op: BinOp,
    pub left: Box<Expr>,
    pub right: Box<Expr>,
}

/// A cast expression: `x as nat`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprCast {
    pub expr: Box<Expr>,
    pub ty: Type,
}

/// An `if` expression with an `else` branch: `if a { b } else { c }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprIf {
    pub cond: Box<Expr>,
    pub then_branch: Block,
    pub else_branch: Box<Else>,
}

/// What follows `else`: another conditional, or a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Else {
    Block(Block),
    If(ExprIf),
}

/// A struct literal expression: `Machine { pc: v, pstate: p }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprStruct {
    pub path: Path,
    pub fields: Vec<FieldValue>,
    /// The value of the fields left out: `Machine { pc: v, ..state }`.
    pub rest: Option<Box<Expr>>,
}

/// A field-value pair in a struct literal: `pc: v`, or `pc` for the shorthand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldValue {
    pub member: String,
    pub value: Option<Expr>,
}

/// A value guarded by a claim: `asserted(c, v)`.
///
/// The value where the claim holds, and unconstrained where it does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprAsserted {
    pub holds: Box<Expr>,
    pub value: Box<Expr>,
}

/// A unary operator: `!`, `-`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Not,
    Neg,
}

/// A binary operator: `+`, `==`, `==>`.
///
/// `And` and `Or` are the boolean operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Imply,
    Equiv,
}

impl Use {
    /// A path imported in every build.
    pub fn plain(path: impl Into<String>) -> Use {
        Use {
            path: path.into(),
            ghost: false,
        }
    }

    /// A path only used by ghost code.
    pub fn ghost(path: impl Into<String>) -> Use {
        Use {
            path: path.into(),
            ghost: true,
        }
    }
}

impl Path {
    /// A path of one segment: `divrm`.
    pub fn plain(ident: impl Into<String>) -> Path {
        Path {
            segments: vec![PathSegment::plain(ident)],
        }
    }

    /// A path of one segment carrying const generic arguments: `Bits<32>`.
    pub fn generic(ident: impl Into<String>, generics: impl IntoIterator<Item = u64>) -> Path {
        Path {
            segments: vec![PathSegment::generic(ident, generics)],
        }
    }

    /// This path with one more segment: `Bits::<32>::new`.
    #[must_use]
    pub fn push(mut self, segment: PathSegment) -> Path {
        self.segments.push(segment);
        self
    }
}

impl PathSegment {
    pub fn plain(ident: impl Into<String>) -> PathSegment {
        PathSegment {
            ident: ident.into(),
            generics: Vec::new(),
        }
    }

    pub fn generic(
        ident: impl Into<String>,
        generics: impl IntoIterator<Item = u64>,
    ) -> PathSegment {
        PathSegment {
            ident: ident.into(),
            generics: generics.into_iter().collect(),
        }
    }
}

impl Type {
    /// A type named by one path segment: `Machine`.
    pub fn named(ident: impl Into<String>) -> Type {
        Type::Path(Path::plain(ident))
    }
}

impl Local {
    /// A binding of one name.
    pub fn bind(ident: impl Into<String>, value: Expr) -> Local {
        Local {
            pat: Pat::Ident(ident.into()),
            value,
        }
    }
}

impl FieldValue {
    pub fn new(member: impl Into<String>, value: Expr) -> FieldValue {
        FieldValue {
            member: member.into(),
            value: Some(value),
        }
    }

    /// A field taking the value of the local that shares its name.
    pub fn shorthand(member: impl Into<String>) -> FieldValue {
        FieldValue {
            member: member.into(),
            value: None,
        }
    }
}

impl Block {
    pub fn new(locals: Vec<Local>, tail: Expr) -> Block {
        Block {
            locals,
            tail: Box::new(tail),
        }
    }

    /// A block that binds nothing and takes the value of one expression.
    pub fn value(tail: Expr) -> Block {
        Block::new(Vec::new(), tail)
    }
}

impl Expr {
    pub fn int(value: impl Into<BigInt>) -> Expr {
        Expr::Lit(Lit::Int(LitInt {
            value: value.into(),
        }))
    }

    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the parameter is the boolean literal this constructs"
    )]
    pub fn bool(value: bool) -> Expr {
        Expr::Lit(Lit::Bool(value))
    }

    /// Anything named by one path segment, such as a local.
    pub fn path(ident: impl Into<String>) -> Expr {
        Expr::Path(Path::plain(ident))
    }

    pub fn call(func: Path, args: Vec<Expr>) -> Expr {
        Expr::Call(ExprCall { func, args })
    }

    pub fn method(
        receiver: Expr,
        method: impl Into<String>,
        generics: impl IntoIterator<Item = u64>,
        args: Vec<Expr>,
    ) -> Expr {
        Expr::MethodCall(ExprMethodCall {
            receiver: Box::new(receiver),
            method: method.into(),
            generics: generics.into_iter().collect(),
            args,
        })
    }

    pub fn field(base: Expr, member: impl Into<String>) -> Expr {
        Expr::Field(ExprField {
            base: Box::new(base),
            member: member.into(),
        })
    }

    pub fn unary(op: UnOp, expr: Expr) -> Expr {
        Expr::Unary(ExprUnary {
            op,
            expr: Box::new(expr),
        })
    }

    pub fn binary(op: BinOp, left: Expr, right: Expr) -> Expr {
        Expr::Binary(ExprBinary {
            op,
            left: Box::new(left),
            right: Box::new(right),
        })
    }

    /// Boolean and: `a && b`.
    pub fn and(left: Expr, right: Expr) -> Expr {
        Expr::binary(BinOp::And, left, right)
    }

    /// Boolean or: `a || b`.
    pub fn or(left: Expr, right: Expr) -> Expr {
        Expr::binary(BinOp::Or, left, right)
    }

    pub fn cast(expr: Expr, ty: Type) -> Expr {
        Expr::Cast(ExprCast {
            expr: Box::new(expr),
            ty,
        })
    }

    pub fn conditional(cond: Expr, then_branch: Block, else_branch: Else) -> Expr {
        Expr::If(ExprIf {
            cond: Box::new(cond),
            then_branch,
            else_branch: Box::new(else_branch),
        })
    }

    pub fn asserted(holds: Expr, value: Expr) -> Expr {
        Expr::Asserted(ExprAsserted {
            holds: Box::new(holds),
            value: Box::new(value),
        })
    }
}

impl UnOp {
    /// The operator as Verus writes it.
    pub fn token(self) -> &'static str {
        match self {
            UnOp::Not => "!",
            UnOp::Neg => "-",
        }
    }
}

impl BinOp {
    /// The operator as Verus writes it.
    pub fn token(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::And => "&&",
            BinOp::Or => "||",
            BinOp::Imply => "==>",
            BinOp::Equiv => "<==>",
        }
    }
}
