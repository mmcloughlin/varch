use std::fmt::{self, Write};

use crate::{types, uni};

pub struct Generator<W: Write> {
    writer: W,
}

impl<W: Write> Generator<W> {
    pub fn new(writer: W) -> Self {
        Self { writer }
    }

    pub fn generate(&mut self, program: &uni::Program) -> fmt::Result {
        for (i, decl) in program.decls.iter().enumerate() {
            if i > 0 {
                writeln!(self.writer)?;
            }
            self.gen_decl(decl)?;
        }
        Ok(())
    }

    fn bits_type(n: u8) -> &'static str {
        match n {
            1..=8 => "u8",
            9..=16 => "u16",
            17..=32 => "u32",
            _ => "u64",
        }
    }

    fn gen_type(&mut self, ty: &types::Type) -> fmt::Result {
        match ty {
            types::Type::Bits(n) => write!(self.writer, "{}", Self::bits_type(*n)),
            types::Type::Named(name) => write!(self.writer, "{name}"),
        }
    }

    fn gen_decl(&mut self, decl: &uni::Decl) -> fmt::Result {
        match decl {
            uni::Decl::Struct(s) => self.gen_struct(s),
            uni::Decl::Enum(e) => self.gen_enum(e),
            uni::Decl::Func(f) => self.gen_func(f),
        }
    }

    fn gen_struct(&mut self, s: &types::DeclStruct) -> fmt::Result {
        writeln!(self.writer, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
        writeln!(self.writer, "pub struct {} {{", s.name)?;
        for field in &s.fields {
            write!(self.writer, "    pub {}: ", field.name)?;
            self.gen_type(&field.ty)?;
            writeln!(self.writer, ",")?;
        }
        writeln!(self.writer, "}}")
    }

    fn gen_enum(&mut self, e: &types::DeclEnum) -> fmt::Result {
        writeln!(self.writer, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
        writeln!(self.writer, "pub enum {} {{", e.name)?;
        for variant in &e.variants {
            writeln!(self.writer, "    {variant},")?;
        }
        writeln!(self.writer, "}}")
    }

    fn gen_func(&mut self, f: &uni::DeclFunc) -> fmt::Result {
        write!(self.writer, "pub fn {}(", f.name)?;
        for (i, param) in f.params.iter().enumerate() {
            if i > 0 {
                write!(self.writer, ", ")?;
            }
            write!(self.writer, "{}: ", param.name)?;
            self.gen_type(&param.ty)?;
        }
        write!(self.writer, ") -> Option<")?;
        self.gen_type(&f.ret)?;
        write!(self.writer, ">")?;
        writeln!(self.writer, " {{")?;
        for stmt in &f.body {
            write!(self.writer, "    ")?;
            self.gen_stmt(stmt)?;
            writeln!(self.writer)?;
        }
        writeln!(self.writer, "}}")
    }

    fn gen_stmt(&mut self, stmt: &uni::Stmt) -> fmt::Result {
        match stmt {
            uni::Stmt::Let(s) => {
                write!(self.writer, "let ")?;
                self.gen_pattern(&s.pattern)?;
                write!(self.writer, " = ")?;
                self.gen_expr(&s.value)?;
                write!(self.writer, ";")
            }
            uni::Stmt::Return(e) => {
                write!(self.writer, "return Some(")?;
                self.gen_expr(e)?;
                write!(self.writer, ");")
            }
        }
    }

    fn gen_pattern(&mut self, pat: &uni::Pattern) -> fmt::Result {
        match pat {
            uni::Pattern::Wildcard => write!(self.writer, "_"),
            uni::Pattern::Var(name) => write!(self.writer, "{name}"),
            uni::Pattern::Lit(lit) => write!(self.writer, "{lit}"),
            uni::Pattern::Variant(enum_name, variant) => {
                write!(self.writer, "{enum_name}::{variant}")
            }
            uni::Pattern::Struct(s) => {
                write!(self.writer, "{} {{ ", s.name)?;
                for (i, field) in s.fields.iter().enumerate() {
                    if i > 0 {
                        write!(self.writer, ", ")?;
                    }
                    write!(self.writer, "{}: ", field.name)?;
                    self.gen_pattern(&field.pattern)?;
                }
                write!(self.writer, " }}")
            }
        }
    }

    fn gen_expr(&mut self, expr: &uni::Expr) -> fmt::Result {
        match expr {
            uni::Expr::Var(name) => write!(self.writer, "{name}"),
            uni::Expr::Lit(lit) => write!(self.writer, "{lit}"),
            uni::Expr::Variant(enum_name, variant) => {
                write!(self.writer, "{enum_name}::{variant}")
            }
            uni::Expr::Call(c) => {
                write!(self.writer, "{}(", c.func)?;
                for (i, arg) in c.args.iter().enumerate() {
                    if i > 0 {
                        write!(self.writer, ", ")?;
                    }
                    self.gen_expr(arg)?;
                }
                write!(self.writer, ")?")
            }
            uni::Expr::Struct(s) => {
                write!(self.writer, "{} {{ ", s.name)?;
                for (i, field) in s.fields.iter().enumerate() {
                    if i > 0 {
                        write!(self.writer, ", ")?;
                    }
                    write!(self.writer, "{}: ", field.name)?;
                    self.gen_expr(&field.value)?;
                }
                write!(self.writer, " }}")
            }
            uni::Expr::Field(expr, name) => {
                self.gen_expr(expr)?;
                write!(self.writer, ".{name}")
            }
            uni::Expr::Binary(b) => {
                write!(self.writer, "(")?;
                self.gen_expr(&b.left)?;
                let op = match b.op {
                    uni::BinOp::Eq => " == ",
                    uni::BinOp::Ne => " != ",
                    uni::BinOp::Or => " || ",
                    uni::BinOp::And => " && ",
                };
                write!(self.writer, "{op}")?;
                self.gen_expr(&b.right)?;
                write!(self.writer, ")")
            }
            uni::Expr::Match(m) => {
                write!(self.writer, "match ")?;
                self.gen_expr(&m.scrutinee)?;
                writeln!(self.writer, " {{")?;
                for case in &m.cases {
                    write!(self.writer, "        ")?;
                    self.gen_pattern(&case.pattern)?;
                    if let Some(guard) = &case.guard {
                        write!(self.writer, " if ")?;
                        self.gen_expr(guard)?;
                    }
                    write!(self.writer, " => Some(")?;
                    self.gen_expr(&case.body)?;
                    writeln!(self.writer, "),")?;
                }
                writeln!(self.writer, "        _ => None,")?;
                write!(self.writer, "    }}?")
            }
        }
    }
}
