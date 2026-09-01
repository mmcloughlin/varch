//! The bidirectional AST, as bidsl source.
//!
//! The one rendering that has to round-trip: `tests/parse.rs` parses what it
//! writes and compares the trees.

use std::fmt::{self, Write};

use crate::bi;
use crate::print::Printer;
use crate::types;

/// Writes bidsl source.
///
/// A struct and an enum declaration are written here rather than beside the
/// types they render, because they are bidsl's syntax for them and the
/// unidirectional dump borrows it.
#[derive(Debug)]
pub struct Writer<'a, W: Write> {
    out: &'a mut Printer<W>,
}

impl<'a, W: Write> Writer<'a, W> {
    pub fn new(out: &'a mut Printer<W>) -> Self {
        Self { out }
    }

    /// Every declaration, separated by a blank line.
    pub fn file(&mut self, file: &bi::File) -> fmt::Result {
        for (i, d) in file.decls.iter().enumerate() {
            if i > 0 {
                writeln!(self.out)?;
            }
            self.decl(d)?;
            writeln!(self.out)?;
        }
        Ok(())
    }

    fn decl(&mut self, d: &bi::Decl) -> fmt::Result {
        match &d.x {
            bi::DeclKind::Struct(s) => self.struct_decl(s),
            bi::DeclKind::Enum(e) => self.enum_decl(e),
            bi::DeclKind::Mapping(m) => self.mapping(m),
        }
    }

    pub(crate) fn struct_decl(&mut self, s: &types::DeclStruct) -> fmt::Result {
        writeln!(self.out, "struct {} {{", s.name)?;
        self.out.indent();
        for field in &s.fields {
            self.out.write_indent()?;
            writeln!(self.out, "{}: {},", field.name, field.ty)?;
        }
        self.out.dedent();
        write!(self.out, "}}")
    }

    pub(crate) fn enum_decl(&mut self, e: &types::DeclEnum) -> fmt::Result {
        writeln!(self.out, "enum {} {{", e.name)?;
        self.out.indent();
        for variant in &e.variants {
            self.out.write_indent()?;
            writeln!(self.out, "{variant},")?;
        }
        self.out.dedent();
        write!(self.out, "}}")
    }

    fn mapping(&mut self, m: &bi::DeclMapping) -> fmt::Result {
        if m.is_extern() {
            write!(self.out, "extern ")?;
        }
        write!(self.out, "mapping {} (", m.name)?;
        write!(self.out, "{}: {}", m.params.left.name, m.params.left.ty)?;
        write!(self.out, ") <-> (")?;
        write!(self.out, "{}: {}", m.params.right.name, m.params.right.ty)?;

        let clauses = match &m.definition {
            bi::Definition::Clauses(clauses) => clauses,
            bi::Definition::Extern => return write!(self.out, ");"),
        };
        writeln!(self.out, ") {{")?;

        self.out.indent();
        for c in clauses {
            self.out.write_indent()?;
            self.clause(c)?;
            writeln!(self.out, ",")?;
        }
        self.out.dedent();
        write!(self.out, "}}")
    }

    fn clause(&mut self, c: &bi::Clause) -> fmt::Result {
        self.value(&c.x.left)?;
        write!(self.out, " <-> ")?;
        self.value(&c.x.right)
    }

    fn value(&mut self, v: &bi::Value) -> fmt::Result {
        match &v.x {
            bi::ValueKind::Var(name) => write!(self.out, "{name}"),
            bi::ValueKind::BitsLit(lit) => write!(self.out, "{lit}"),
            bi::ValueKind::Variant(v) => write!(self.out, "{}::{}", v.enum_name, v.variant),
            bi::ValueKind::Struct(s) => {
                write!(self.out, "{} {{ ", s.name)?;
                for (i, field) in s.fields.iter().enumerate() {
                    if i > 0 {
                        write!(self.out, ", ")?;
                    }
                    write!(self.out, "{}", field.name)?;
                    if let Some(v) = &field.value {
                        write!(self.out, ": ")?;
                        self.value(v)?;
                    }
                }
                write!(self.out, " }}")
            }
            bi::ValueKind::Tuple(elems) => {
                write!(self.out, "(")?;
                for (i, elem) in elems.iter().enumerate() {
                    if i > 0 {
                        write!(self.out, ", ")?;
                    }
                    self.value(elem)?;
                }
                write!(self.out, ")")
            }
            bi::ValueKind::Default(e) => {
                write!(self.out, "default(")?;
                self.expr(e)?;
                write!(self.out, ")")
            }
            bi::ValueKind::Call(call) => {
                write!(self.out, "{}(", call.mapping)?;
                self.value(&call.arg)?;
                write!(self.out, ")")
            }
        }
    }

    fn expr(&mut self, e: &bi::Expr) -> fmt::Result {
        match &e.x {
            bi::ExprKind::Var(name) => write!(self.out, "{name}"),
            bi::ExprKind::BitsLit(lit) => write!(self.out, "{lit}"),
            bi::ExprKind::Variant(v) => write!(self.out, "{}::{}", v.enum_name, v.variant),
        }
    }
}
