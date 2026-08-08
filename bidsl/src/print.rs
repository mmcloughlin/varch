use std::fmt::{self, Write};

use crate::{bi, types, uni};

#[derive(Debug)]
pub struct Printer<W: Write> {
    writer: W,
    indent: usize,
}

impl<W: Write> Printer<W> {
    pub fn new(writer: W) -> Self {
        Self { writer, indent: 0 }
    }

    fn write_indent(&mut self) -> fmt::Result {
        for _ in 0..self.indent {
            write!(self.writer, "    ")?;
        }
        Ok(())
    }

    fn indented(&mut self, f: impl FnOnce(&mut Self) -> fmt::Result) -> fmt::Result {
        self.indent += 1;
        let result = f(self);
        self.indent -= 1;
        result
    }

    // Shared types

    fn print_type(&mut self, ty: &types::Type) -> fmt::Result {
        match ty {
            types::Type::Bits(n) => write!(self.writer, "bits({n})"),
            types::Type::Bounded(b) => write!(self.writer, "u{}({})", b.backing, b.max),
            types::Type::Named(name) => write!(self.writer, "{name}"),
            types::Type::Tuple(elems) => {
                write!(self.writer, "(")?;
                for (i, elem) in elems.iter().enumerate() {
                    if i > 0 {
                        write!(self.writer, ", ")?;
                    }
                    self.print_type(elem)?;
                }
                write!(self.writer, ")")
            }
        }
    }

    fn print_struct(&mut self, s: &types::DeclStruct) -> fmt::Result {
        writeln!(self.writer, "struct {} {{", s.name)?;
        self.indented(|p| {
            for field in &s.fields {
                p.write_indent()?;
                write!(p.writer, "{}: ", field.name)?;
                p.print_type(&field.ty)?;
                writeln!(p.writer, ",")?;
            }
            Ok(())
        })?;
        write!(self.writer, "}}")
    }

    fn print_enum(&mut self, e: &types::DeclEnum) -> fmt::Result {
        writeln!(self.writer, "enum {} {{", e.name)?;
        self.indented(|p| {
            for variant in &e.variants {
                p.write_indent()?;
                writeln!(p.writer, "{variant},")?;
            }
            Ok(())
        })?;
        write!(self.writer, "}}")
    }

    // Bidirectional AST

    pub fn print_bi_file(&mut self, file: &bi::File) -> fmt::Result {
        for import in &file.imports {
            writeln!(self.writer, "import {};", import.target)?;
        }
        if !file.imports.is_empty() && !file.decls.is_empty() {
            writeln!(self.writer)?;
        }
        for (i, decl) in file.decls.iter().enumerate() {
            if i > 0 {
                writeln!(self.writer)?;
            }
            self.print_bi_decl(decl)?;
            writeln!(self.writer)?;
        }
        Ok(())
    }

    fn print_bi_decl(&mut self, decl: &bi::Decl) -> fmt::Result {
        match &decl.x {
            bi::DeclKind::Struct(s) => self.print_struct(s),
            bi::DeclKind::Enum(e) => self.print_enum(e),
            bi::DeclKind::Mapping(m) => self.print_bi_mapping(m),
        }
    }

    fn print_bi_mapping(&mut self, m: &bi::DeclMapping) -> fmt::Result {
        write!(self.writer, "mapping {} (", m.name)?;
        write!(self.writer, "{}: ", m.left.name)?;
        self.print_type(&m.left.ty)?;
        write!(self.writer, ") <-> (")?;
        write!(self.writer, "{}: ", m.right.name)?;
        self.print_type(&m.right.ty)?;
        write!(self.writer, ")")?;

        if m.context.is_empty() {
            writeln!(self.writer, " {{")?;
        } else {
            writeln!(self.writer)?;
            self.write_indent()?;
            write!(self.writer, "    context (")?;
            for (i, ctx) in m.context.iter().enumerate() {
                if i > 0 {
                    write!(self.writer, ", ")?;
                }
                self.print_bi_ctx_param(ctx)?;
            }
            write!(self.writer, ")")?;
            writeln!(self.writer)?;
            self.write_indent()?;
            writeln!(self.writer, "{{")?;
        }

        self.indented(|p| {
            for stmt in &m.body {
                p.write_indent()?;
                p.print_bi_stmt(stmt)?;
                writeln!(p.writer)?;
            }
            Ok(())
        })?;
        write!(self.writer, "}}")
    }

    fn print_bi_ctx_param(&mut self, ctx: &bi::CtxParam) -> fmt::Result {
        match ctx.dir {
            None => {}
            Some(bi::Dir::Forward) => write!(self.writer, "fwd ")?,
            Some(bi::Dir::Backward) => write!(self.writer, "back ")?,
        }
        write!(self.writer, "{}: ", ctx.name)?;
        self.print_type(&ctx.ty)
    }

    fn print_bi_stmt(&mut self, stmt: &bi::Stmt) -> fmt::Result {
        match &stmt.x {
            bi::StmtKind::Assign(a) => {
                self.print_bi_value(&a.left)?;
                write!(self.writer, " <-> ")?;
                self.print_bi_value(&a.right)?;
                write!(self.writer, ";")
            }
            bi::StmtKind::Call(c) => {
                self.print_bi_value(&c.left)?;
                write!(self.writer, " <-> {}(", c.func)?;
                for (i, ctx) in c.context.iter().enumerate() {
                    if i > 0 {
                        write!(self.writer, ", ")?;
                    }
                    self.print_bi_ctx(ctx)?;
                }
                write!(self.writer, ") <-> ")?;
                self.print_bi_value(&c.right)?;
                write!(self.writer, ";")
            }
            bi::StmtKind::Match(m) => self.print_bi_match(m),
        }
    }

    fn print_bi_ctx(&mut self, ctx: &bi::Ctx) -> fmt::Result {
        match ctx.dir {
            None => {}
            Some(bi::Dir::Forward) => write!(self.writer, "fwd ")?,
            Some(bi::Dir::Backward) => write!(self.writer, "back ")?,
        }
        write!(self.writer, "{}: ", ctx.name)?;
        self.print_bi_expr(&ctx.value)
    }

    fn print_bi_match(&mut self, m: &bi::StmtMatch) -> fmt::Result {
        write!(self.writer, "match ")?;
        self.print_bi_value(&m.left)?;
        write!(self.writer, " <-> ")?;
        self.print_bi_value(&m.right)?;
        writeln!(self.writer, " {{")?;
        self.indented(|p| {
            for case in &m.cases {
                p.write_indent()?;
                p.print_bi_match_arm(&case.left)?;
                write!(p.writer, " <-> ")?;
                p.print_bi_match_arm(&case.right)?;
                writeln!(p.writer, ",")?;
            }
            Ok(())
        })?;
        self.write_indent()?;
        write!(self.writer, "}}")
    }

    fn print_bi_match_arm(&mut self, arm: &bi::MatchArm) -> fmt::Result {
        self.print_bi_value(&arm.value)?;
        if let Some(guard) = &arm.guard {
            write!(self.writer, " if ")?;
            self.print_bi_expr(guard)?;
        }
        Ok(())
    }

    fn print_bi_value(&mut self, value: &bi::Value) -> fmt::Result {
        match &value.x {
            bi::ValueKind::Var(name) => write!(self.writer, "{name}"),
            bi::ValueKind::BitsLit(lit) => write!(self.writer, "{lit}"),
            bi::ValueKind::Variant(v) => self.print_bi_variant(v),
            bi::ValueKind::Struct(s) => {
                write!(self.writer, "{} {{ ", s.name)?;
                for (i, field) in s.fields.iter().enumerate() {
                    if i > 0 {
                        write!(self.writer, ", ")?;
                    }
                    write!(self.writer, "{}", field.name)?;
                    if let Some(v) = &field.value {
                        write!(self.writer, ": ")?;
                        self.print_bi_field_value(v)?;
                    }
                }
                write!(self.writer, " }}")
            }
            bi::ValueKind::Tuple(elems) => {
                write!(self.writer, "(")?;
                for (i, elem) in elems.iter().enumerate() {
                    if i > 0 {
                        write!(self.writer, ", ")?;
                    }
                    self.print_bi_value(elem)?;
                }
                write!(self.writer, ")")
            }
        }
    }

    fn print_bi_variant(&mut self, v: &bi::Variant) -> fmt::Result {
        write!(self.writer, "{}::{}", v.enum_name, v.variant)
    }

    fn print_bi_field_value(&mut self, fv: &bi::FieldValue) -> fmt::Result {
        match &fv.x {
            bi::FieldValueKind::Var(name) => write!(self.writer, "{name}"),
            bi::FieldValueKind::Variant(v) => self.print_bi_variant(v),
            bi::FieldValueKind::Default(expr) => {
                write!(self.writer, "default(")?;
                self.print_bi_expr(expr)?;
                write!(self.writer, ")")
            }
        }
    }

    fn print_bi_expr(&mut self, expr: &bi::Expr) -> fmt::Result {
        match &expr.x {
            bi::ExprKind::Var(name) => write!(self.writer, "{name}"),
            bi::ExprKind::BitsLit(lit) => write!(self.writer, "{lit}"),
            bi::ExprKind::Variant(v) => write!(self.writer, "{}::{}", v.enum_name, v.variant),
            bi::ExprKind::Binary(b) => {
                self.print_bi_expr(&b.left)?;
                let op = match b.op {
                    bi::BinOp::Eq => " == ",
                    bi::BinOp::Ne => " != ",
                    bi::BinOp::Or => " || ",
                    bi::BinOp::And => " && ",
                };
                write!(self.writer, "{op}")?;
                self.print_bi_expr(&b.right)
            }
        }
    }

    // Unidirectional AST

    pub fn print_uni_program(&mut self, program: &uni::Program) -> fmt::Result {
        for (i, decl) in program.decls.iter().enumerate() {
            if i > 0 {
                writeln!(self.writer)?;
            }
            self.print_uni_decl(decl)?;
            writeln!(self.writer)?;
        }
        Ok(())
    }

    fn print_uni_decl(&mut self, decl: &uni::Decl) -> fmt::Result {
        match decl {
            uni::Decl::Struct(s) => self.print_struct(s),
            uni::Decl::Enum(e) => self.print_enum(e),
            uni::Decl::Func(f) => self.print_uni_func(f),
        }
    }

    fn print_uni_func(&mut self, f: &uni::DeclFunc) -> fmt::Result {
        write!(self.writer, "fn {}(", f.name)?;
        for (i, param) in f.params.iter().enumerate() {
            if i > 0 {
                write!(self.writer, ", ")?;
            }
            write!(self.writer, "{}: ", param.name)?;
            self.print_type(&param.ty)?;
        }
        write!(self.writer, ") -> ")?;
        self.print_type(&f.ret)?;
        writeln!(self.writer, " {{")?;
        self.indented(|p| {
            for stmt in &f.body {
                p.write_indent()?;
                p.print_uni_stmt(stmt)?;
                writeln!(p.writer)?;
            }
            Ok(())
        })?;
        write!(self.writer, "}}")
    }

    fn print_uni_stmt(&mut self, stmt: &uni::Stmt) -> fmt::Result {
        match stmt {
            uni::Stmt::Let(s) => {
                write!(self.writer, "let ")?;
                self.print_uni_pattern(&s.pattern)?;
                write!(self.writer, " = ")?;
                self.print_uni_expr(&s.value)?;
                write!(self.writer, ";")
            }
            uni::Stmt::Return(e) => {
                write!(self.writer, "return ")?;
                self.print_uni_expr(e)?;
                write!(self.writer, ";")
            }
        }
    }

    fn print_uni_pattern(&mut self, pat: &uni::Pattern) -> fmt::Result {
        match pat {
            uni::Pattern::Wildcard => write!(self.writer, "_"),
            uni::Pattern::Var(name) => write!(self.writer, "{name}"),
            uni::Pattern::BitsLit(lit) => write!(self.writer, "{lit}"),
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
                    self.print_uni_pattern(&field.pattern)?;
                }
                write!(self.writer, " }}")
            }
            uni::Pattern::Tuple(elems) => {
                write!(self.writer, "(")?;
                for (i, elem) in elems.iter().enumerate() {
                    if i > 0 {
                        write!(self.writer, ", ")?;
                    }
                    self.print_uni_pattern(elem)?;
                }
                write!(self.writer, ")")
            }
        }
    }

    fn print_uni_expr(&mut self, expr: &uni::Expr) -> fmt::Result {
        match expr {
            uni::Expr::Var(name) => write!(self.writer, "{name}"),
            uni::Expr::BitsLit(b) => write!(self.writer, "{b}"),
            uni::Expr::Variant(v) => {
                write!(self.writer, "{}::{}", v.enum_name, v.variant)
            }
            uni::Expr::Call(c) => {
                write!(self.writer, "{}(", c.func)?;
                for (i, arg) in c.args.iter().enumerate() {
                    if i > 0 {
                        write!(self.writer, ", ")?;
                    }
                    self.print_uni_expr(arg)?;
                }
                write!(self.writer, ")")
            }
            uni::Expr::Struct(s) => {
                write!(self.writer, "{} {{ ", s.name)?;
                for (i, field) in s.fields.iter().enumerate() {
                    if i > 0 {
                        write!(self.writer, ", ")?;
                    }
                    write!(self.writer, "{}: ", field.name)?;
                    self.print_uni_expr(&field.value)?;
                }
                write!(self.writer, " }}")
            }
            uni::Expr::Field(fa) => {
                self.print_uni_expr(&fa.expr)?;
                write!(self.writer, ".{}", fa.name)
            }
            uni::Expr::Binary(b) => {
                write!(self.writer, "(")?;
                self.print_uni_expr(&b.left)?;
                let op = match b.op {
                    uni::BinOp::Eq => " == ",
                    uni::BinOp::Ne => " != ",
                    uni::BinOp::Or => " || ",
                    uni::BinOp::And => " && ",
                };
                write!(self.writer, "{op}")?;
                self.print_uni_expr(&b.right)?;
                write!(self.writer, ")")
            }
            uni::Expr::Match(m) => {
                write!(self.writer, "match ")?;
                self.print_uni_expr(&m.scrutinee)?;
                writeln!(self.writer, " {{")?;
                self.indented(|p| {
                    for case in &m.cases {
                        p.write_indent()?;
                        p.print_uni_pattern(&case.pattern)?;
                        if let Some(guard) = &case.guard {
                            write!(p.writer, " if ")?;
                            p.print_uni_expr(guard)?;
                        }
                        write!(p.writer, " => ")?;
                        p.print_uni_expr(&case.body)?;
                        writeln!(p.writer, ",")?;
                    }
                    Ok(())
                })?;
                self.write_indent()?;
                write!(self.writer, "}}")
            }
            uni::Expr::Tuple(elems) => {
                write!(self.writer, "(")?;
                for (i, elem) in elems.iter().enumerate() {
                    if i > 0 {
                        write!(self.writer, ", ")?;
                    }
                    self.print_uni_expr(elem)?;
                }
                write!(self.writer, ")")
            }
        }
    }
}
