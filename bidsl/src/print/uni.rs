//! Dumping the unidirectional AST.

use std::fmt::{self, Write};

use crate::print::Printer;
use crate::uni;

/// Writes the unidirectional AST for inspection.
#[derive(Debug)]
pub struct Writer<W: Write> {
    out: Printer<W>,
}

impl<W: Write> Writer<W> {
    pub fn new(writer: W) -> Self {
        Self {
            out: Printer::new(writer),
        }
    }

    pub fn program(&mut self, program: &uni::Program) -> fmt::Result {
        for (i, d) in program.decls.iter().enumerate() {
            if i > 0 {
                writeln!(self.out)?;
            }
            self.decl(d)?;
            writeln!(self.out)?;
        }
        Ok(())
    }

    fn decl(&mut self, d: &uni::Decl) -> fmt::Result {
        match d {
            uni::Decl::Struct(s) => write!(self.out, "{s}"),
            uni::Decl::Enum(e) => write!(self.out, "{e}"),
            uni::Decl::Func(f) => self.func(f),
        }
    }

    fn func(&mut self, f: &uni::DeclFunc) -> fmt::Result {
        write!(self.out, "fn {}(", f.name)?;
        for (i, param) in f.params.iter().enumerate() {
            if i > 0 {
                write!(self.out, ", ")?;
            }
            write!(self.out, "{}: {}", param.name, param.ty)?;
        }
        writeln!(self.out, ") -> {} {{", f.ret)?;
        self.out.indent();
        self.lets(&f.body)?;
        write!(self.out, "return ")?;
        self.expr(&f.body.value)?;
        writeln!(self.out, ";")?;
        self.out.dedent();
        write!(self.out, "}}")
    }

    fn lets(&mut self, block: &uni::Block) -> fmt::Result {
        for binding in &block.lets {
            write!(self.out, "let ")?;
            self.pattern(&binding.pattern)?;
            write!(self.out, " = ")?;
            self.expr(&binding.value)?;
            writeln!(self.out, ";")?;
        }
        Ok(())
    }

    fn pattern(&mut self, pat: &uni::Pattern) -> fmt::Result {
        match pat {
            uni::Pattern::Wildcard => write!(self.out, "_"),
            uni::Pattern::Var(name) => write!(self.out, "{name}"),
            uni::Pattern::BitsLit(lit) => write!(self.out, "{lit}"),
            uni::Pattern::Variant(v) => write!(self.out, "{v}"),
            uni::Pattern::Struct(s) if s.fields.is_empty() => write!(self.out, "{} {{}}", s.name),
            uni::Pattern::Struct(s) => {
                write!(self.out, "{} {{ ", s.name)?;
                for (i, field) in s.fields.iter().enumerate() {
                    if i > 0 {
                        write!(self.out, ", ")?;
                    }
                    write!(self.out, "{}: ", field.name)?;
                    self.pattern(&field.pattern)?;
                }
                write!(self.out, " }}")
            }
            uni::Pattern::Tuple(elems) => {
                write!(self.out, "(")?;
                for (i, elem) in elems.iter().enumerate() {
                    if i > 0 {
                        write!(self.out, ", ")?;
                    }
                    self.pattern(elem)?;
                }
                write!(self.out, ")")
            }
        }
    }

    fn expr(&mut self, e: &uni::Expr) -> fmt::Result {
        match e {
            uni::Expr::Var(name) => write!(self.out, "{name}"),
            uni::Expr::BitsLit(literal) => write!(self.out, "{}", literal.lit),
            uni::Expr::Variant(v) => write!(self.out, "{v}"),
            uni::Expr::Call(c) => {
                write!(self.out, "{}(", call_name(c))?;
                for (i, arg) in c.args.iter().enumerate() {
                    if i > 0 {
                        write!(self.out, ", ")?;
                    }
                    self.expr(arg)?;
                }
                write!(self.out, ")")
            }
            uni::Expr::Struct(s) if s.fields.is_empty() => write!(self.out, "{} {{}}", s.name),
            uni::Expr::Struct(s) => {
                write!(self.out, "{} {{ ", s.name)?;
                for (i, field) in s.fields.iter().enumerate() {
                    if i > 0 {
                        write!(self.out, ", ")?;
                    }
                    write!(self.out, "{}: ", field.name)?;
                    self.expr(&field.value)?;
                }
                write!(self.out, " }}")
            }
            uni::Expr::Field(fa) => {
                self.expr(&fa.expr)?;
                write!(self.out, ".{}", fa.name)
            }
            uni::Expr::Match(m) => self.match_expr(m),
            uni::Expr::Tuple(elems) => {
                write!(self.out, "(")?;
                for (i, elem) in elems.iter().enumerate() {
                    if i > 0 {
                        write!(self.out, ", ")?;
                    }
                    self.expr(elem)?;
                }
                write!(self.out, ")")
            }
        }
    }

    fn match_expr(&mut self, m: &uni::ExprMatch) -> fmt::Result {
        write!(self.out, "match ")?;
        self.expr(&m.scrutinee)?;
        writeln!(self.out, " {{")?;
        self.out.indent();
        for case in &m.cases {
            self.pattern(&case.pattern)?;
            write!(self.out, " => ")?;
            self.case_body(&case.body)?;
        }
        self.out.dedent();
        write!(self.out, "}}")
    }

    /// One arm's value, on its line where it binds nothing.
    fn case_body(&mut self, body: &uni::Block) -> fmt::Result {
        if body.lets.is_empty() {
            self.expr(&body.value)?;
            return writeln!(self.out, ",");
        }
        writeln!(self.out, "{{")?;
        self.out.indent();
        self.lets(body)?;
        self.expr(&body.value)?;
        writeln!(self.out)?;
        self.out.dedent();
        writeln!(self.out, "}},")
    }
}

/// The function being called in the given direction.
fn call_name(c: &uni::ExprCall) -> String {
    match &c.callee {
        uni::Callee::Mapping(name) => c.dir.function_name(name).to_string(),
        uni::Callee::Arith(map) => {
            let arrow = match c.dir {
                uni::Dir::Forward => "->",
                uni::Dir::Backward => "<-",
            };
            format!("({} {arrow} {})", map.argument_expression(), map.result)
        }
    }
}
