//! Printing a residual as ASL.
//!
//! The output is ASL the reference implementation parses, not merely
//! ASL-shaped text. It is output only: nothing parses it back.
//!
//! The `Display` impls for `ir`'s types live here rather than beside those
//! types, so that one module knows ASL's syntax. Indentation is the one thing
//! `Display` cannot carry, so statements go through [`Printer`], which holds
//! the sink and the depth.
//!
//! A residual's conditional has no direct ASL spelling, because its arms both
//! carry statements and hand back the values they decided, where ASL's
//! conditional expression takes only expressions and its conditional statement
//! has no value. Arms that are bare values print as the reference's own
//! conditional expression; anything else takes the declaration and assignment
//! form.

use std::fmt::{self, Display, Write as _};

use num_bigint::BigInt;

use crate::ir::{
    Assign, Binder, Binop, Block, Call, ConstraintKind, Expr, ExprKind, Field, If, IntConstraint,
    Read, Residual, Stmt, Ty, Unop, Write,
};

/// One nesting level of indentation.
const INDENT: &str = "    ";

// Statements, the only nodes that need to know how deep they are.

impl Display for Residual {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Printer::new(f).residual(self)
    }
}

impl Display for Stmt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Printer::new(f).stmt(self)
    }
}

/// Writes statements to a sink, tracking how deep they are.
struct Printer<W> {
    out: W,
    depth: usize,
}

impl<W: fmt::Write> Printer<W> {
    fn new(out: W) -> Self {
        Printer { out, depth: 0 }
    }

    /// One line at the current depth.
    fn line(&mut self, args: fmt::Arguments<'_>) -> fmt::Result {
        for _ in 0..self.depth {
            self.out.write_str(INDENT)?;
        }
        self.out.write_fmt(args)?;
        self.out.write_char('\n')
    }

    /// Whatever `body` writes, one level further in.
    fn nested(&mut self, body: impl FnOnce(&mut Self) -> fmt::Result) -> fmt::Result {
        self.depth += 1;
        let result = body(self);
        self.depth -= 1;
        result
    }

    fn residual(&mut self, residual: &Residual) -> fmt::Result {
        self.line(format_args!(
            "// {} from {}",
            residual.encoding, residual.function
        ))?;
        self.out
            .write_fmt(format_args!("func {}(", residual.encoding))?;
        separated(&mut self.out, &residual.params, ", ", |out, field| {
            write!(out, "{}: {}", field.name, field.ty)
        })?;
        self.out.write_str(")\nbegin\n")?;
        self.nested(|printer| printer.stmts(&residual.body.stmts))?;
        self.out.write_str("end;\n")
    }

    fn stmts(&mut self, stmts: &[Stmt]) -> fmt::Result {
        stmts.iter().try_for_each(|stmt| self.stmt(stmt))
    }

    fn stmt(&mut self, stmt: &Stmt) -> fmt::Result {
        match stmt {
            Stmt::Let(binding) => self.line(format_args!(
                "let {} : {} = {};",
                binding.name, binding.ty, binding.value
            )),
            Stmt::LetTuple(binding) => self.let_tuple(binding.binders.as_slice(), &binding.value),
            Stmt::Call(called) => self.line(format_args!("{called};")),
            Stmt::Assign(assign) => self.assign(assign),
            Stmt::Write(write) => {
                self.line(format_args!("{} = {};", Fields::of(write), write.value))
            }
            Stmt::If(conditional) => self.conditional(conditional),
            Stmt::Assert(condition) => self.line(format_args!("assert {condition};")),
        }
    }

    /// A tuple binder carries no type annotation in ASL, so the types the
    /// residual holds go unprinted.
    fn let_tuple(&mut self, binders: &[Binder], value: &Expr) -> fmt::Result {
        let mut names = String::new();
        separated(&mut names, binders, ", ", |out, binder| match binder {
            Binder::Bind(field) => out.write_str(&field.name),
            Binder::Discard => out.write_char('-'),
        })?;
        self.line(format_args!("let ({names}) = {value};"))
    }

    /// ASL spells a write through an accessor as an assignment to the call
    /// that reads it.
    fn assign(&mut self, assign: &Assign) -> fmt::Result {
        let mut target = String::new();
        invocation(&mut target, &assign.name, &assign.params, &assign.args)?;
        self.line(format_args!("{target} = {};", assign.value))
    }

    /// A conditional, in whichever of the two forms fits its arms.
    fn conditional(&mut self, conditional: &If) -> fmt::Result {
        if arms_are_expressions(conditional) {
            return self.conditional_expr(conditional);
        }
        self.conditional_stmt(conditional)
    }

    /// `let x : t = if g then a else b;`, and the tuple form for several.
    fn conditional_expr(&mut self, conditional: &If) -> fmt::Result {
        let mut bound = String::new();
        match conditional.binds.as_slice() {
            [only] => write!(bound, "{} : {}", only.name, only.ty)?,
            binds => {
                bound.push('(');
                separated(&mut bound, binds, ", ", |out, bind| {
                    out.write_str(&bind.name)
                })?;
                bound.push(')');
            }
        }
        let arm = |block: &Block| -> Result<String, fmt::Error> {
            let mut text = String::new();
            match block.values().unwrap_or_default() {
                [only] => write!(text, "{only}")?,
                values => {
                    text.push('(');
                    separated(&mut text, values, ", ", |out, value| write!(out, "{value}"))?;
                    text.push(')');
                }
            }
            Ok(text)
        };
        self.line(format_args!(
            "let {bound} = if {} then {} else {};",
            conditional.guard,
            arm(&conditional.then)?,
            arm(&conditional.otherwise)?
        ))
    }

    /// The statement form, with the names the arms decide declared ahead of
    /// it and assigned at the end of whichever arm reaches its end.
    fn conditional_stmt(&mut self, conditional: &If) -> fmt::Result {
        for bind in &conditional.binds {
            self.line(format_args!("var {} : {};", bind.name, bind.ty))?;
        }
        self.line(format_args!("if {} then", conditional.guard))?;
        self.nested(|printer| printer.arm(&conditional.then, &conditional.binds))?;
        // ASL has no empty block, so an empty arm is left out. The `then`
        // arm cannot be, and gets `pass` instead.
        if !is_empty(&conditional.otherwise) {
            self.line(format_args!("else"))?;
            self.nested(|printer| printer.arm(&conditional.otherwise, &conditional.binds))?;
        }
        self.line(format_args!("end;"))
    }

    /// One arm's statements, then the assignments it hands back.
    fn arm(&mut self, block: &Block, binds: &[Field]) -> fmt::Result {
        if is_empty(block) {
            return self.line(format_args!("pass;"));
        }
        self.stmts(&block.stmts)?;
        for (bind, value) in binds.iter().zip(block.values().unwrap_or_default()) {
            self.line(format_args!("{} = {value};", bind.name))?;
        }
        Ok(())
    }
}

/// Whether both arms are a bare value, which ASL's conditional expression
/// can say directly.
fn arms_are_expressions(conditional: &If) -> bool {
    !conditional.binds.is_empty()
        && [&conditional.then, &conditional.otherwise]
            .iter()
            .all(|arm| arm.stmts.is_empty() && arm.values().is_some())
}

/// Whether an arm would print as nothing.
fn is_empty(block: &Block) -> bool {
    block.stmts.is_empty() && block.values().unwrap_or_default().is_empty()
}

// Expressions and types, none of which break a line.

impl Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            ExprKind::Int(number) => write!(f, "{number}"),
            ExprKind::Bool(true) => f.write_str("TRUE"),
            ExprKind::Bool(false) => f.write_str("FALSE"),
            // The empty bitvector literal is legal ASL; a binary format of
            // zero bits would still write a digit.
            ExprKind::Bits(bits) => match self.ty.width().unwrap_or(0) as usize {
                0 => f.write_str("''"),
                width => write!(f, "'{bits:0width$b}'"),
            },
            ExprKind::Label(name) | ExprKind::Var(name) => f.write_str(name),
            ExprKind::Str(text) => write!(f, "{text:?}"),
            // A word operator needs a space after it; a symbol does not.
            ExprKind::Unop(unary) if unary.op == Unop::Not => {
                write!(f, "NOT {}", unary.operand)
            }
            ExprKind::Unop(unary) => write!(f, "{}{}", unary.op, unary.operand),
            ExprKind::Binop(binary) => {
                write!(f, "({} {} {})", binary.left, binary.op, binary.right)
            }
            ExprKind::Call(called) => write!(f, "{called}"),
            ExprKind::Slice(slice) => write!(
                f,
                "{}[{} +: {}]",
                slice.value, slice.range.offset, slice.range.width
            ),
            ExprKind::Concat(parts) => {
                f.write_char('(')?;
                separated(f, parts, " :: ", |out, part| write!(out, "{part}"))?;
                f.write_char(')')
            }
            ExprKind::GetField(field) => write!(f, "{}.{}", field.value, field.field),
            ExprKind::Read(read) => write!(f, "{}", Fields::of(read)),
            ExprKind::Arbitrary => write!(f, "ARBITRARY : {}", self.ty),
        }
    }
}

impl Display for Call {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        invocation(f, &self.name, &self.params, &self.args)
    }
}

/// A name with its parameters and arguments, which is how ASL writes both an
/// ordinary call and an accessor.
fn invocation<W: fmt::Write>(
    out: &mut W,
    name: &str,
    params: &[BigInt],
    args: &[Expr],
) -> fmt::Result {
    out.write_str(name)?;
    if !params.is_empty() {
        out.write_char('{')?;
        separated(out, params, ", ", |out, param| write!(out, "{param}"))?;
        out.write_char('}')?;
    }
    out.write_char('(')?;
    separated(out, args, ", ", |out, arg| write!(out, "{arg}"))?;
    out.write_char(')')
}

/// A machine state name with the fields an access names.
struct Fields<'a> {
    state: &'a str,
    fields: &'a [String],
}

impl<'a> Fields<'a> {
    fn of(access: impl Into<Fields<'a>>) -> Fields<'a> {
        access.into()
    }
}

impl<'a> From<&'a Read> for Fields<'a> {
    fn from(read: &'a Read) -> Self {
        Fields {
            state: &read.state,
            fields: &read.fields,
        }
    }
}

impl<'a> From<&'a Write> for Fields<'a> {
    fn from(write: &'a Write) -> Self {
        Fields {
            state: &write.state,
            fields: &write.fields,
        }
    }
}

impl Display for Fields<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.state)?;
        if self.fields.is_empty() {
            return Ok(());
        }
        f.write_str(".[")?;
        separated(f, self.fields, ", ", |out, field| out.write_str(field))?;
        f.write_char(']')
    }
}

impl Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ty::Bits(width) => write!(f, "bits({width})"),
            Ty::Int(ConstraintKind::UnConstrained) => f.write_str("integer"),
            Ty::Int(ConstraintKind::WellConstrained(constraints)) => {
                f.write_str("integer{")?;
                separated(f, constraints, ", ", |out, one| write!(out, "{one}"))?;
                f.write_char('}')
            }
            Ty::Bool => f.write_str("boolean"),
            Ty::Str => f.write_str("string"),
            Ty::Tuple(parts) => {
                f.write_char('(')?;
                separated(f, parts, ", ", |out, part| write!(out, "{part}"))?;
                f.write_char(')')
            }
            Ty::Named(name) => f.write_str(name),
        }
    }
}

impl Display for IntConstraint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IntConstraint::Exact(number) => write!(f, "{number}"),
            IntConstraint::Range(interval) => write!(f, "{}..{}", interval.low, interval.high),
        }
    }
}

impl Display for Unop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Unop::Bnot => "!",
            Unop::Neg => "-",
            Unop::Not => "NOT",
        })
    }
}

impl Display for Binop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Binop::Add => "+",
            Binop::Sub => "-",
            Binop::Mul => "*",
            Binop::Div => "DIV",
            Binop::Divrm => "DIVRM",
            Binop::Mod => "MOD",
            Binop::Shl => "<<",
            Binop::Shr => ">>",
            Binop::Pow => "^",
            Binop::And => "AND",
            Binop::Or => "OR",
            Binop::Xor => "XOR",
            Binop::Eq => "==",
            Binop::Ne => "!=",
            Binop::Lt => "<",
            Binop::Le => "<=",
            Binop::Gt => ">",
            Binop::Ge => ">=",
            Binop::Band => "&&",
            Binop::Bor => "||",
            Binop::Impl => "==>",
            Binop::Beq => "<=>",
        })
    }
}

/// Several items, each written by `write`, with `separator` between them.
fn separated<W: fmt::Write, T>(
    out: &mut W,
    items: &[T],
    separator: &str,
    mut write: impl FnMut(&mut W, &T) -> fmt::Result,
) -> fmt::Result {
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            out.write_str(separator)?;
        }
        write(out, item)?;
    }
    Ok(())
}
