use std::fmt::{self, Write};

use crate::{bi, linearize, types, uni};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Spec,
    Exec,
}

pub struct Generator<W: Write> {
    writer: W,
    indent: usize,
}

impl<W: Write> Generator<W> {
    pub fn new(writer: W) -> Self {
        Self { writer, indent: 0 }
    }

    fn write_indent(&mut self) -> fmt::Result {
        for _ in 0..self.indent {
            write!(self.writer, "    ")?;
        }
        Ok(())
    }

    fn indent(&mut self) {
        self.indent += 1;
    }

    fn dedent(&mut self) {
        self.indent -= 1;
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

    pub fn generate_file(&mut self, file: &bi::File) -> fmt::Result {
        writeln!(self.writer, "use vstd::prelude::*;")?;
        for import in &file.imports {
            writeln!(self.writer, "use crate::{}::*;", import.name)?;
        }
        writeln!(self.writer)?;
        writeln!(self.writer, "verus! {{")?;

        for decl in &file.decls {
            writeln!(self.writer)?;
            match &decl.x {
                bi::DeclKind::Struct(s) => self.gen_struct(s)?,
                bi::DeclKind::Enum(e) => self.gen_enum(e)?,
                bi::DeclKind::Mapping(m) => self.gen_mapping(m)?,
            }
        }

        writeln!(self.writer)?;
        writeln!(self.writer, "}} // verus!")
    }

    fn gen_struct(&mut self, s: &types::DeclStruct) -> fmt::Result {
        writeln!(self.writer, "#[derive(Debug, PartialEq, Eq)]")?;
        writeln!(self.writer, "pub struct {} {{", s.name)?;
        for field in &s.fields {
            write!(self.writer, "    pub {}: ", field.name)?;
            self.gen_type(&field.ty)?;
            writeln!(self.writer, ",")?;
        }
        writeln!(self.writer, "}}")
    }

    fn gen_enum(&mut self, e: &types::DeclEnum) -> fmt::Result {
        writeln!(self.writer, "#[derive(Debug, PartialEq, Eq)]")?;
        writeln!(self.writer, "pub enum {} {{", e.name)?;
        for variant in &e.variants {
            writeln!(self.writer, "    {variant},")?;
        }
        writeln!(self.writer, "}}")
    }

    fn gen_mapping(&mut self, mapping: &bi::DeclMapping) -> fmt::Result {
        let fns = linearize::MappingFunctions::build(mapping);

        self.gen_spec_func(&fns.forward)?;
        writeln!(self.writer)?;
        self.gen_exec_func(&fns.forward)?;
        writeln!(self.writer)?;
        self.gen_spec_func(&fns.backward)?;
        writeln!(self.writer)?;
        self.gen_exec_func(&fns.backward)?;
        writeln!(self.writer)?;
        self.gen_proof_lemma(mapping, &fns.backward, &fns.forward)
    }

    fn gen_params(&mut self, params: &[uni::FuncParam]) -> fmt::Result {
        for (i, param) in params.iter().enumerate() {
            if i > 0 {
                write!(self.writer, ", ")?;
            }
            write!(self.writer, "{}: ", param.name)?;
            self.gen_type(&param.ty)?;
        }
        Ok(())
    }

    fn is_fallible(expr: &uni::Expr) -> bool {
        matches!(expr, uni::Expr::Call(_) | uni::Expr::Match(_))
    }

    /// Spec function: each fallible `?` binding becomes a nested match on Option.
    fn gen_spec_func(&mut self, func: &uni::DeclFunc) -> fmt::Result {
        write!(self.writer, "spec fn spec_{}(", func.name)?;
        self.gen_params(&func.params)?;
        write!(self.writer, ") -> Option<")?;
        self.gen_type(&func.ret)?;
        writeln!(self.writer, "> {{")?;
        self.indent();

        let mut open_matches: u32 = 0;

        for stmt in &func.body {
            match stmt {
                uni::Stmt::Let(s) => {
                    if Self::is_fallible(&s.value) {
                        self.write_indent()?;
                        write!(self.writer, "match ")?;
                        self.gen_expr(&s.value, Mode::Spec)?;
                        writeln!(self.writer, " {{")?;
                        self.indent();
                        self.write_indent()?;
                        write!(self.writer, "Some(")?;
                        self.gen_pattern(&s.pattern)?;
                        writeln!(self.writer, ") => {{")?;
                        self.indent();
                        open_matches += 1;
                    } else {
                        self.write_indent()?;
                        write!(self.writer, "let ")?;
                        self.gen_pattern(&s.pattern)?;
                        write!(self.writer, " = ")?;
                        self.gen_expr(&s.value, Mode::Spec)?;
                        writeln!(self.writer, ";")?;
                    }
                }
                uni::Stmt::Return(e) => {
                    self.write_indent()?;
                    write!(self.writer, "Some(")?;
                    self.gen_expr(e, Mode::Spec)?;
                    writeln!(self.writer, ")")?;
                }
            }
        }

        for _ in 0..open_matches {
            self.dedent();
            self.write_indent()?;
            writeln!(self.writer, "}}")?;
            self.write_indent()?;
            writeln!(self.writer, "_ => None,")?;
            self.dedent();
            self.write_indent()?;
            writeln!(self.writer, "}}")?;
        }

        self.dedent();
        writeln!(self.writer, "}}")
    }

    fn gen_exec_func(&mut self, func: &uni::DeclFunc) -> fmt::Result {
        write!(self.writer, "exec fn {}(", func.name)?;
        self.gen_params(&func.params)?;
        write!(self.writer, ") -> Option<")?;
        self.gen_type(&func.ret)?;
        writeln!(self.writer, ">")?;
        self.indent();
        self.write_indent()?;
        write!(self.writer, "returns spec_{}(", func.name)?;
        for (i, param) in func.params.iter().enumerate() {
            if i > 0 {
                write!(self.writer, ", ")?;
            }
            write!(self.writer, "{}", param.name)?;
        }
        writeln!(self.writer, "),")?;
        self.dedent();
        writeln!(self.writer, "{{")?;
        self.indent();
        for stmt in &func.body {
            self.gen_stmt(stmt)?;
        }
        self.dedent();
        writeln!(self.writer, "}}")
    }

    fn gen_stmt(&mut self, stmt: &uni::Stmt) -> fmt::Result {
        self.write_indent()?;
        match stmt {
            uni::Stmt::Let(s) => {
                write!(self.writer, "let ")?;
                self.gen_pattern(&s.pattern)?;
                write!(self.writer, " = ")?;
                self.gen_expr(&s.value, Mode::Exec)?;
                writeln!(self.writer, ";")
            }
            uni::Stmt::Return(e) => {
                write!(self.writer, "Some(")?;
                self.gen_expr(e, Mode::Exec)?;
                writeln!(self.writer, ")")
            }
        }
    }

    fn gen_proof_lemma(
        &mut self,
        mapping: &bi::DeclMapping,
        back_func: &uni::DeclFunc,
        fwd_func: &uni::DeclFunc,
    ) -> fmt::Result {
        write!(
            self.writer,
            "proof fn lemma_{}_decode_encode_round_trip(",
            mapping.name
        )?;
        self.gen_params(&back_func.params)?;
        writeln!(self.writer, ")")?;
        self.indent();
        self.write_indent()?;
        writeln!(self.writer, "ensures")?;
        self.indent();
        self.write_indent()?;
        write!(self.writer, "spec_{}_back(", mapping.name)?;
        for (i, param) in back_func.params.iter().enumerate() {
            if i > 0 {
                write!(self.writer, ", ")?;
            }
            write!(self.writer, "{}", param.name)?;
        }
        writeln!(self.writer, ") matches Some({}) ==>", mapping.left.name)?;
        self.indent();
        self.write_indent()?;
        write!(
            self.writer,
            "spec_{}_fwd({}",
            mapping.name, mapping.left.name
        )?;
        for param in fwd_func.params.iter().skip(1) {
            write!(self.writer, ", {}", param.name)?;
        }
        writeln!(self.writer, ") == Some({}),", back_func.params[0].name)?;
        self.dedent();
        self.dedent();
        self.dedent();
        writeln!(self.writer, "{{")?;
        writeln!(self.writer, "}}")
    }

    fn gen_pattern(&mut self, pat: &uni::Pattern) -> fmt::Result {
        match pat {
            uni::Pattern::Wildcard => write!(self.writer, "_"),
            uni::Pattern::Var(name) => write!(self.writer, "{name}"),
            uni::Pattern::Lit(lit) => write!(self.writer, "{lit}"),
            uni::Pattern::Variant(v) => {
                write!(self.writer, "{}::{}", v.enum_name, v.variant)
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

    fn gen_expr(&mut self, expr: &uni::Expr, mode: Mode) -> fmt::Result {
        match expr {
            uni::Expr::Var(name) => write!(self.writer, "{name}"),
            uni::Expr::Lit(lit) => write!(self.writer, "{lit}"),
            uni::Expr::Variant(v) => {
                write!(self.writer, "{}::{}", v.enum_name, v.variant)
            }
            uni::Expr::Call(c) => {
                if mode == Mode::Spec {
                    write!(self.writer, "spec_")?;
                }
                write!(self.writer, "{}(", c.func)?;
                for (i, arg) in c.args.iter().enumerate() {
                    if i > 0 {
                        write!(self.writer, ", ")?;
                    }
                    self.gen_expr(arg, mode)?;
                }
                write!(self.writer, ")")?;
                if mode == Mode::Exec {
                    write!(self.writer, "?")?;
                }
                Ok(())
            }
            uni::Expr::Struct(s) => {
                write!(self.writer, "{} {{ ", s.name)?;
                for (i, field) in s.fields.iter().enumerate() {
                    if i > 0 {
                        write!(self.writer, ", ")?;
                    }
                    write!(self.writer, "{}: ", field.name)?;
                    self.gen_expr(&field.value, mode)?;
                }
                write!(self.writer, " }}")
            }
            uni::Expr::Field(fa) => {
                self.gen_expr(&fa.expr, mode)?;
                write!(self.writer, ".{}", fa.name)
            }
            uni::Expr::Binary(b) => {
                write!(self.writer, "(")?;
                self.gen_expr(&b.left, mode)?;
                let op = match b.op {
                    uni::BinOp::Eq => " == ",
                    uni::BinOp::Ne => " != ",
                    uni::BinOp::Or => " || ",
                    uni::BinOp::And => " && ",
                };
                write!(self.writer, "{op}")?;
                self.gen_expr(&b.right, mode)?;
                write!(self.writer, ")")
            }
            uni::Expr::Match(m) => {
                write!(self.writer, "match ")?;
                self.gen_expr(&m.scrutinee, mode)?;
                writeln!(self.writer, " {{")?;
                self.indent();
                for case in &m.cases {
                    self.write_indent()?;
                    self.gen_pattern(&case.pattern)?;
                    if let Some(guard) = &case.guard {
                        write!(self.writer, " if ")?;
                        self.gen_expr(guard, mode)?;
                    }
                    write!(self.writer, " => Some(")?;
                    self.gen_expr(&case.body, mode)?;
                    writeln!(self.writer, "),")?;
                }
                self.write_indent()?;
                writeln!(self.writer, "_ => None,")?;
                self.dedent();
                self.write_indent()?;
                write!(self.writer, "}}")?;
                if mode == Mode::Exec {
                    write!(self.writer, "?")?;
                }
                Ok(())
            }
        }
    }
}
