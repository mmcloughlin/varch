//! Printing the bidirectional AST as bidsl source.

use std::fmt::{self, Write};

use crate::bi;
use crate::print::Printer;

/// The file as bidsl source.
pub fn source(file: &bi::File) -> Result<String, fmt::Error> {
    let mut text = String::new();
    Writer::new(&mut text).file(file)?;
    Ok(text)
}

/// Writes bidsl source.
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
            bi::DeclKind::Struct(s) => write!(self.out, "{s}"),
            bi::DeclKind::Enum(e) => write!(self.out, "{e}"),
            bi::DeclKind::Mapping(m) => self.mapping(m),
        }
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
            bi::ValueKind::Struct(s) if s.fields.is_empty() => write!(self.out, "{} {{}}", s.name),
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
            bi::ValueKind::Arith(arith) => self.arith(&arith.arg, &arith.ops),
        }
    }

    /// `ops` applied to `arg`, parenthesised as the grammar requires.
    fn arith(&mut self, arg: &bi::Value, ops: &[bi::ArithOp]) -> fmt::Result {
        let Some((last, rest)) = ops.split_last() else {
            return self.value(arg);
        };
        if rest.is_empty() {
            self.value(arg)?;
        } else {
            write!(self.out, "(")?;
            self.arith(arg, rest)?;
            write!(self.out, ")")?;
        }
        write!(self.out, " {} {}", last.operator, last.operand)
    }

    fn expr(&mut self, e: &bi::Expr) -> fmt::Result {
        write!(self.out, "{}", e.x)
    }
}
