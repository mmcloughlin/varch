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

/// The value as bidsl source.
impl fmt::Display for bi::ValueKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Writer::new(f).value(self)
    }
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
            bi::DeclKind::ExternType(t) => write!(self.out, "extern type {};", t.name),
            bi::DeclKind::ExternMapping(sig) => {
                write!(self.out, "extern ")?;
                self.signature(sig)?;
                write!(self.out, ";")
            }
        }
    }

    fn mapping(&mut self, m: &bi::DeclMapping) -> fmt::Result {
        self.signature(&m.sig)?;
        writeln!(self.out, " {{")?;

        self.out.indent();
        for c in &m.clauses {
            self.clause(c)?;
            writeln!(self.out, ",")?;
        }
        self.out.dedent();
        write!(self.out, "}}")
    }

    fn signature(&mut self, sig: &bi::Signature) -> fmt::Result {
        let bi::Ends { left, right } = &sig.ends;
        write!(self.out, "mapping {} ", sig.name)?;
        write!(self.out, "({}: {})", left.param.name, left.param.ty)?;
        if left.total {
            write!(self.out, " total")?;
        }
        write!(self.out, " <-> ")?;
        if right.total {
            write!(self.out, "total ")?;
        }
        write!(self.out, "({}: {})", right.param.name, right.param.ty)
    }

    fn clause(&mut self, c: &bi::Clause) -> fmt::Result {
        self.value(&c.x.left.x)?;
        write!(self.out, " <-> ")?;
        self.value(&c.x.right.x)
    }

    fn value(&mut self, v: &bi::ValueKind) -> fmt::Result {
        match v {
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
                        self.value(&v.x)?;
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
                    self.value(&elem.x)?;
                }
                write!(self.out, ")")
            }
            bi::ValueKind::Default(e) => {
                write!(self.out, "default(")?;
                self.expr(e)?;
                write!(self.out, ")")
            }
            bi::ValueKind::Apply(apply) => self.apply(apply),
        }
    }

    /// A map applied to its argument, parenthesised as the grammar requires.
    fn apply(&mut self, apply: &bi::Apply) -> fmt::Result {
        match (apply.map.fixity(), &apply.arg.x) {
            (bi::Fixity::Postfix, arg) => {
                self.operand(arg)?;
                write!(self.out, " {}", apply.map)
            }
            (bi::Fixity::Infix, bi::ValueKind::Tuple(elems)) => {
                for (i, elem) in elems.iter().enumerate() {
                    if i > 0 {
                        write!(self.out, " {} ", apply.map)?;
                    }
                    self.operand(&elem.x)?;
                }
                Ok(())
            }
            (bi::Fixity::Prefix | bi::Fixity::Infix, arg) => {
                write!(self.out, "{}(", apply.map)?;
                self.value(arg)?;
                write!(self.out, ")")
            }
        }
    }

    /// A value an operator applies to.
    ///
    /// Parentheses are added around the value if it is written with an
    /// operator.
    fn operand(&mut self, v: &bi::ValueKind) -> fmt::Result {
        if v.is_operator() {
            write!(self.out, "(")?;
            self.value(v)?;
            write!(self.out, ")")
        } else {
            self.value(v)
        }
    }

    fn expr(&mut self, e: &bi::Expr) -> fmt::Result {
        write!(self.out, "{}", e.x)
    }
}
