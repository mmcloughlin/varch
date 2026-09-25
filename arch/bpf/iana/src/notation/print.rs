//! Printing the syntax tree as a description.

// Apply strict enum matching to ensure all nodes are printed.
#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt::{self, Display};

use crate::notation::{Atomicity, Description, Expr, Place, Stmt, Type, UnOp};

impl Display for Description {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Description::Statement(stmt) => stmt.fmt(f),
            Description::Note(note) => f.write_str(note.text()),
        }
    }
}

impl Display for Stmt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Stmt::Assign(assign) => {
                if assign.atomicity == Atomicity::Atomic {
                    f.write_str("lock ")?;
                }
                write!(f, "{} {} {}", assign.place, assign.op.token(), assign.value)
            }
            Stmt::Branch(branch) => write!(f, "if {} goto +{}", branch.cond, branch.target),
            Stmt::Goto(target) => write!(f, "goto +{target}"),
            Stmt::Call(target) => write!(f, "call PC += {target}"),
            Stmt::Return => f.write_str("return"),
        }
    }
}

impl Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Place::Field(field) => write!(f, "{field}"),
            Place::Ident(ident) => f.write_str(ident),
            Place::Deref(expr) => write!(f, "{}{}", UnOp::Deref.token(), Nested(expr)),
        }
    }
}

impl Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expr::Field(field) => write!(f, "{field}"),
            Expr::Ident(ident) => f.write_str(ident),
            Expr::Lit(value) => write!(f, "{value}"),
            Expr::Unary(unary) => write!(f, "{}{}", unary.op.token(), Nested(&unary.expr)),
            Expr::Binary(binary) => write!(
                f,
                "{} {} {}",
                Nested(&binary.left),
                binary.op.token(),
                Nested(&binary.right)
            ),
            Expr::Cast(cast) => write!(f, "({}){}", cast.ty, Nested(&cast.expr)),
            Expr::Call(call) => {
                write!(f, "{}(", call.func)?;
                for (index, arg) in call.args.iter().enumerate() {
                    if index > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{arg}")?;
                }
                f.write_str(")")
            }
            Expr::Conditional(conditional) => write!(
                f,
                "{} ? {} : {}",
                Nested(&conditional.cond),
                Nested(&conditional.then_branch),
                Nested(&conditional.else_branch)
            ),
        }
    }
}

impl Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Int(int_type) => write!(f, "{int_type}"),
            Type::Pointer(int_type) => write!(f, "{int_type} *"),
        }
    }
}

/// An expression printed as the operand of another, parenthesised where it
/// is a binary or a conditional.
struct Nested<'a>(&'a Expr);

impl Display for Nested<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Expr::Binary(_) | Expr::Conditional(_) => write!(f, "({})", self.0),
            Expr::Field(_)
            | Expr::Ident(_)
            | Expr::Lit(_)
            | Expr::Unary(_)
            | Expr::Cast(_)
            | Expr::Call(_) => self.0.fmt(f),
        }
    }
}
