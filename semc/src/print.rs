//! Printing an encoding's semantics as ASL.

use std::fmt::{self, Display, Write as _};

use num_bigint::BigInt;

use crate::boundary::UNDEFINED_NAME;
use crate::ir::{
    Access, Assign, Binder, Binop, Block, Call, ConstraintKind, Expr, ExprKind, Field, FuncName,
    If, IntConstraint, Read, Semantics, Stmt, Ty, Unop, Write,
};

/// One nesting level of indentation.
const INDENT: &str = "    ";

impl Display for Semantics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Printer::new(f).semantics(self)
    }
}

impl Display for Stmt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Printer::new(f).stmt(self)
    }
}

/// Prints semantics as ASL.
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

    fn semantics(&mut self, semantics: &Semantics) -> fmt::Result {
        self.line(format_args!(
            "// {} from {}",
            semantics.encoding, semantics.function
        ))?;
        self.out
            .write_fmt(format_args!("func {}(", semantics.encoding))?;
        separated(&mut self.out, &semantics.params, ", ", |out, field| {
            write!(out, "{}: {}", field.name, field.ty)
        })?;
        self.out.write_str(")\nbegin\n")?;
        self.nested(|printer| printer.block(&semantics.body))?;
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
            Stmt::Unreachable => self.line(format_args!("unreachable;")),
            Stmt::Undefined => self.line(format_args!("{UNDEFINED_NAME}();")),
        }
    }

    fn let_tuple(&mut self, binders: &[Binder], value: &Expr) -> fmt::Result {
        let mut names = String::new();
        separated(&mut names, binders, ", ", |out, binder| match binder {
            Binder::Bind(field) => out.write_str(&field.name),
            Binder::Discard => out.write_char('-'),
        })?;
        self.line(format_args!("let ({names}) = {value};"))
    }

    fn assign(&mut self, assign: &Assign) -> fmt::Result {
        // A write through an accessor is an assignment to the call that reads
        // it.
        let mut target = String::new();
        invocation(&mut target, &assign.callee, &assign.params, &assign.args)?;
        self.line(format_args!("{target} = {};", assign.value))
    }

    /// A conditional, in whichever of the two forms fits its arms.
    ///
    /// ASL has no conditional whose arms both carry statements and produce a
    /// value, so only arms that are bare values take the expression form.
    fn conditional(&mut self, conditional: &If) -> fmt::Result {
        if conditional.is_value_expr() {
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
            conditional.cond,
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
        self.line(format_args!("if {} then", conditional.cond))?;
        self.nested(|printer| printer.arm(&conditional.then, &conditional.binds))?;
        // ASL has no empty block. An empty `else` is omitted; an empty
        // `then` cannot be, so it prints `pass`.
        if !conditional.otherwise.is_noop() {
            self.line(format_args!("else"))?;
            self.nested(|printer| printer.arm(&conditional.otherwise, &conditional.binds))?;
        }
        self.line(format_args!("end;"))
    }

    /// A block's statements, or `pass` where it has none, since ASL has no
    /// empty block and an encoding that does nothing has an empty body.
    fn block(&mut self, block: &Block) -> fmt::Result {
        if block.is_noop() {
            return self.line(format_args!("pass;"));
        }
        self.stmts(&block.stmts)
    }

    /// One arm's statements, then the assignments for what it yields.
    fn arm(&mut self, block: &Block, binds: &[Field]) -> fmt::Result {
        self.block(block)?;
        for (bind, value) in binds.iter().zip(block.values().unwrap_or_default()) {
            self.line(format_args!("{} = {value};", bind.name))?;
        }
        Ok(())
    }
}

// Expressions and types, none of which break a line.

impl Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            ExprKind::Int(number) => write!(f, "{number}"),
            ExprKind::Bool(true) => f.write_str("TRUE"),
            ExprKind::Bool(false) => f.write_str("FALSE"),
            ExprKind::Bits(bits) => {
                let width = self.ty.width().expect("a bitvector literal is a bitvector") as usize;
                // The empty literal is legal ASL, where a binary format of
                // zero bits would still write a digit.
                match width {
                    0 => f.write_str("''"),
                    width => write!(f, "'{bits:0width$b}'"),
                }
            }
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
            ExprKind::Atc(value) => write!(f, "({value} as {})", self.ty),
            ExprKind::Call(called) => write!(f, "{called}"),
            ExprKind::Slice(slice) => write!(
                f,
                "{}[{} +: {}]",
                slice.value, slice.range.offset, slice.range.width
            ),
            ExprKind::Bit(bit) => write!(f, "{}[{}]", bit.value, bit.index),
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
        invocation(f, &self.callee, &self.params, &self.args)
    }
}

/// A name with its parameters and arguments, as ASL writes both an ordinary
/// call and an accessor.
fn invocation<W: fmt::Write>(
    out: &mut W,
    callee: &FuncName,
    params: &[BigInt],
    args: &[Expr],
) -> fmt::Result {
    // The source name, not the overload it resolved to: ASL resolves that
    // again from the arguments, and the resolved form has no spelling.
    out.write_str(callee.name())?;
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
pub(crate) struct Fields<'a> {
    state: &'a str,
    access: &'a Access,
}

impl<'a> Fields<'a> {
    pub(crate) fn new(state: &'a str, access: &'a Access) -> Fields<'a> {
        Fields { state, access }
    }

    fn of(access: impl Into<Fields<'a>>) -> Fields<'a> {
        access.into()
    }
}

impl<'a> From<&'a Read> for Fields<'a> {
    fn from(read: &'a Read) -> Self {
        Fields {
            state: &read.state,
            access: &read.access,
        }
    }
}

impl<'a> From<&'a Write> for Fields<'a> {
    fn from(write: &'a Write) -> Self {
        Fields {
            state: &write.state,
            access: &write.access,
        }
    }
}

impl Display for Fields<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.access {
            Access::Whole => f.write_str(self.state),
            // The bracketed form takes two fields or more when assigned to.
            Access::Fields(fields) if fields.len() == 1 => {
                write!(f, "{}.{}", self.state, fields[0])
            }
            Access::Fields(fields) => {
                write!(f, "{}.[", self.state)?;
                separated(f, fields, ", ", |out, field| out.write_str(field))?;
                f.write_char(']')
            }
        }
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
