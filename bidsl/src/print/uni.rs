//! The unidirectional AST, as a dump.

use std::fmt::{self, Write};

use crate::print::{Printer, bi};
use crate::uni;

/// Writes the unidirectional dump: bidsl's declarations, and a function
/// syntax of its own.
#[derive(Debug)]
pub struct Writer<'a, W: Write> {
    out: &'a mut Printer<W>,
}

impl<'a, W: Write> Writer<'a, W> {
    pub fn new(out: &'a mut Printer<W>) -> Self {
        Self { out }
    }

    /// Every declaration, separated by a blank line.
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
            uni::Decl::Struct(s) => bi::Writer::new(self.out).struct_decl(s),
            uni::Decl::Enum(e) => bi::Writer::new(self.out).enum_decl(e),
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
        self.out.write_indent()?;
        write!(self.out, "return ")?;
        self.expr(&f.body.value)?;
        writeln!(self.out, ";")?;
        self.out.dedent();
        write!(self.out, "}}")
    }

    fn lets(&mut self, block: &uni::Block) -> fmt::Result {
        for binding in &block.lets {
            self.out.write_indent()?;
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
            uni::Pattern::Variant(v) => write!(self.out, "{}::{}", v.enum_name, v.variant),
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
            uni::Expr::BitsLit(b) => write!(self.out, "{b}"),
            uni::Expr::Variant(v) => write!(self.out, "{}::{}", v.enum_name, v.variant),
            uni::Expr::Call(c) => {
                write!(self.out, "{}(", c.func)?;
                for (i, arg) in c.args.iter().enumerate() {
                    if i > 0 {
                        write!(self.out, ", ")?;
                    }
                    self.expr(arg)?;
                }
                write!(self.out, ")")
            }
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
            self.out.write_indent()?;
            self.pattern(&case.pattern)?;
            write!(self.out, " => ")?;
            self.case_body(&case.body)?;
        }
        self.out.dedent();
        self.out.write_indent()?;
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
        self.out.write_indent()?;
        self.expr(&body.value)?;
        writeln!(self.out)?;
        self.out.dedent();
        self.out.write_indent()?;
        writeln!(self.out, "}},")
    }
}
