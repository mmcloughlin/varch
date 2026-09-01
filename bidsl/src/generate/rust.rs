//! A bidsl module, as Verus-checked Rust.
//!
//! One writer for the whole rendering, reading outside-in from the module
//! down to the leaves.

use std::fmt::{self, Write};

use crate::diag::Error;
use crate::generate::{CodegenOptions, GENERATED_HEADER, Imports};
use crate::print::Printer;
use crate::program::Program;
use crate::source::{FileId, Ident};
use crate::{bi, project, types, uni};

/// Which of a mapping's two functions is being written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Spec,
    Exec,
}

/// Writes one module of a generated crate.
#[derive(Debug)]
pub(crate) struct Writer<'a, W: Write> {
    out: Printer<W>,
    imports: &'a Imports,
    options: CodegenOptions,
}

impl<'a, W: Write> Writer<'a, W> {
    pub(crate) fn new(writer: W, imports: &'a Imports, options: CodegenOptions) -> Self {
        Self {
            out: Printer::new(writer),
            imports,
            options,
        }
    }

    /// Write one bidsl module as a complete Rust module.
    ///
    /// A generated module states its own imports, which the bidsl source
    /// does not carry.
    pub(crate) fn module(&mut self, program: &Program, id: FileId) -> Result<(), Error> {
        let file = &program.module(id).ast;
        writeln!(self.out, "{GENERATED_HEADER}")?;
        writeln!(self.out)?;
        writeln!(self.out, "use vstd::prelude::*;")?;
        // The trait a declared type's well-formedness is written against, so a
        // module of mappings alone does not import it.
        if file.decls.iter().any(|decl| decl.x.is_type()) {
            writeln!(self.out, "use bidir::WellFormed;")?;
        }
        for module in &self.imports.modules {
            writeln!(self.out, "use {module}::*;")?;
        }
        writeln!(self.out)?;
        writeln!(self.out, "verus! {{")?;

        for decl in &file.decls {
            // An external declaration emits nothing, not even the blank line
            // separating declarations.
            if decl.x.is_extern() {
                continue;
            }
            writeln!(self.out)?;
            match &decl.x {
                bi::DeclKind::Struct(s) => self.struct_def(s)?,
                bi::DeclKind::Enum(e) => self.enum_def(e)?,
                bi::DeclKind::Mapping(m) => self.mapping(m)?,
            }
        }

        writeln!(self.out)?;
        writeln!(self.out, "}} // verus!")?;
        Ok(())
    }

    // Declarations.

    fn struct_def(&mut self, s: &types::DeclStruct) -> fmt::Result {
        writeln!(self.out, "#[derive(Clone, Debug, PartialEq, Eq)]")?;
        writeln!(self.out, "pub struct {} {{", s.name)?;
        for field in &s.fields {
            writeln!(self.out, "    pub {}: {},", field.name, ty(&field.ty))?;
        }
        writeln!(self.out, "}}")?;
        writeln!(self.out)?;
        self.well_formed(&s.name, &s.fields)
    }

    fn enum_def(&mut self, e: &types::DeclEnum) -> fmt::Result {
        writeln!(self.out, "#[derive(Clone, Debug, PartialEq, Eq)]")?;
        writeln!(self.out, "pub enum {} {{", e.name)?;
        for variant in &e.variants {
            writeln!(self.out, "    {variant},")?;
        }
        writeln!(self.out, "}}")?;
        writeln!(self.out)?;
        self.enum_all(e)?;
        writeln!(self.out)?;
        self.well_formed(&e.name, &[])
    }

    /// The `ALL` constant, every variant in declaration order.
    fn enum_all(&mut self, e: &types::DeclEnum) -> fmt::Result {
        writeln!(self.out, "impl {} {{", e.name)?;
        writeln!(
            self.out,
            "    pub const ALL: [Self; {}] = [",
            e.variants.len(),
        )?;
        for variant in &e.variants {
            writeln!(self.out, "        Self::{variant},")?;
        }
        writeln!(self.out, "    ];")?;
        writeln!(self.out, "}}")
    }

    /// The type's well-formedness: the conjunction of its fields', or the
    /// trait's default where it has no fields.
    fn well_formed(&mut self, name: &Ident, fields: &[types::Field]) -> fmt::Result {
        if fields.is_empty() {
            return writeln!(self.out, "impl WellFormed for {name} {{}}");
        }
        writeln!(self.out, "impl WellFormed for {name} {{")?;
        writeln!(self.out, "    open spec fn wf(self) -> bool {{")?;
        if let [field] = fields {
            writeln!(self.out, "        self.{}.wf()", field.name)?;
        } else {
            for field in fields {
                writeln!(self.out, "        &&& self.{}.wf()", field.name)?;
            }
        }
        writeln!(self.out, "    }}")?;
        writeln!(self.out, "}}")
    }

    // Mappings.

    /// A mapping as its two directions, and the lemma over them.
    fn mapping(&mut self, mapping: &bi::DeclMapping) -> Result<(), Error> {
        let fns = project::directions(mapping)?;

        self.spec_func(&fns.forward)?;
        writeln!(self.out)?;
        self.exec_func(&fns.forward)?;
        writeln!(self.out)?;
        self.spec_func(&fns.backward)?;
        writeln!(self.out)?;
        self.exec_func(&fns.backward)?;
        if self.options.proofs {
            writeln!(self.out)?;
            self.round_trip_lemma(mapping, &fns.backward, &fns.forward)?;
        }
        Ok(())
    }

    /// Specification function: each fallible binding becomes a nested match on
    /// `Option`.
    fn spec_func(&mut self, func: &uni::DeclFunc) -> fmt::Result {
        writeln!(
            self.out,
            "pub open spec fn spec_{}({}) -> Option<{}> {{",
            func.name,
            params(&func.params),
            ty(&func.ret),
        )?;
        self.out.indent();
        self.body(&func.body, Mode::Spec)?;
        self.out.dedent();
        writeln!(self.out, "}}")
    }

    /// Executable function, checked against its specification by `returns`.
    fn exec_func(&mut self, func: &uni::DeclFunc) -> fmt::Result {
        writeln!(
            self.out,
            "pub exec fn {}({}) -> Option<{}>",
            func.name,
            params(&func.params),
            ty(&func.ret),
        )?;
        self.out.indent();
        writeln!(
            self.out,
            "returns spec_{}({}),",
            func.name,
            args(&func.params),
        )?;
        self.out.dedent();
        writeln!(self.out, "{{")?;
        self.out.indent();
        self.body(&func.body, Mode::Exec)?;
        self.out.dedent();
        writeln!(self.out, "}}")
    }

    /// The standalone round trip: decoding a value and encoding the result
    /// returns it.
    fn round_trip_lemma(
        &mut self,
        mapping: &bi::DeclMapping,
        back: &uni::DeclFunc,
        fwd: &uni::DeclFunc,
    ) -> fmt::Result {
        let decoded = &mapping.params.left.name;
        writeln!(
            self.out,
            "proof fn lemma_{}_decode_encode_round_trip({})",
            mapping.name,
            params(&back.params),
        )?;
        self.out.indent();
        writeln!(self.out, "ensures")?;
        self.out.indent();
        writeln!(
            self.out,
            "spec_{}_back({}) matches Some({decoded}) ==>",
            mapping.name,
            args(&back.params),
        )?;
        self.out.indent();
        write!(self.out, "spec_{}_fwd({decoded}", mapping.name)?;
        for param in fwd.params.iter().skip(1) {
            write!(self.out, ", {}", param.name)?;
        }
        writeln!(self.out, ") == Some({}),", back.params[0].name)?;
        self.out.dedent();
        self.out.dedent();
        self.out.dedent();
        writeln!(self.out, "{{")?;
        // Lemmas required to relate refined bit values to their raw
        // representations.
        if let Some(builtins) = &self.imports.builtins {
            writeln!(self.out, "    broadcast use {builtins}::group_umax_lemmas;")?;
        }
        writeln!(self.out, "}}")
    }

    // Function bodies.

    /// A block: its bindings, then the value it builds.
    fn body(&mut self, block: &uni::Block, mode: Mode) -> fmt::Result {
        match mode {
            Mode::Spec => self.spec_body(block),
            Mode::Exec => self.exec_body(block),
        }
    }

    /// Spec mode: a fallible binding becomes a match on `Option` nested around
    /// everything after it, so the whole block is one expression.
    fn spec_body(&mut self, block: &uni::Block) -> fmt::Result {
        let mut open_matches: u32 = 0;

        for binding in &block.lets {
            if binding.value.is_fallible() {
                write!(self.out, "match ")?;
                self.expr(&binding.value, Mode::Spec)?;
                writeln!(self.out, " {{")?;
                self.out.indent();
                write!(self.out, "Some(")?;
                self.pattern(&binding.pattern)?;
                writeln!(self.out, ") => {{")?;
                self.out.indent();
                open_matches += 1;
            } else {
                write!(self.out, "let ")?;
                self.pattern(&binding.pattern)?;
                write!(self.out, " = ")?;
                self.expr(&binding.value, Mode::Spec)?;
                writeln!(self.out, ";")?;
            }
        }

        write!(self.out, "Some(")?;
        self.expr(&block.value, Mode::Spec)?;
        writeln!(self.out, ")")?;

        // The depth here is decided by the walk rather than bracketing one
        // stretch of it, so the levels are closed in a second loop.
        for _ in 0..open_matches {
            self.out.dedent();
            writeln!(self.out, "}}")?;
            writeln!(self.out, "_ => None,")?;
            self.out.dedent();
            writeln!(self.out, "}}")?;
        }
        Ok(())
    }

    fn exec_body(&mut self, block: &uni::Block) -> fmt::Result {
        for binding in &block.lets {
            write!(self.out, "let ")?;
            self.pattern(&binding.pattern)?;
            write!(self.out, " = ")?;
            self.expr(&binding.value, Mode::Exec)?;
            writeln!(self.out, ";")?;
        }
        write!(self.out, "Some(")?;
        self.expr(&block.value, Mode::Exec)?;
        writeln!(self.out, ")")
    }

    // Expressions and patterns.

    fn expr(&mut self, expr: &uni::Expr, mode: Mode) -> fmt::Result {
        match expr {
            uni::Expr::Var(name) => write!(self.out, "{name}"),
            uni::Expr::BitsLit(b) => {
                write!(self.out, "b{}::{}({b})", b.width(), from_bits_ctor(mode))
            }
            uni::Expr::Variant(v) => write!(self.out, "{}::{}", v.enum_name, v.variant),
            uni::Expr::Call(c) => {
                if mode == Mode::Spec {
                    write!(self.out, "spec_")?;
                }
                write!(self.out, "{}(", c.func)?;
                for (i, arg) in c.args.iter().enumerate() {
                    if i > 0 {
                        write!(self.out, ", ")?;
                    }
                    self.expr(arg, mode)?;
                }
                write!(self.out, ")")?;
                if mode == Mode::Exec {
                    write!(self.out, "?")?;
                }
                Ok(())
            }
            uni::Expr::Struct(s) => {
                write!(self.out, "{} {{ ", s.name)?;
                for (i, field) in s.fields.iter().enumerate() {
                    if i > 0 {
                        write!(self.out, ", ")?;
                    }
                    // Field shorthand when the value is the field's own name.
                    match &field.value {
                        uni::Expr::Var(name) if *name == field.name => {
                            write!(self.out, "{name}")?;
                        }
                        value => {
                            write!(self.out, "{}: ", field.name)?;
                            self.expr(value, mode)?;
                        }
                    }
                }
                write!(self.out, " }}")
            }
            uni::Expr::Field(fa) => {
                self.expr(&fa.expr, mode)?;
                write!(self.out, ".{}", fa.name)
            }
            uni::Expr::Match(m) => self.match_expr(m, mode),
            uni::Expr::Tuple(elems) => {
                write!(self.out, "(")?;
                for (i, elem) in elems.iter().enumerate() {
                    if i > 0 {
                        write!(self.out, ", ")?;
                    }
                    self.expr(elem, mode)?;
                }
                write!(self.out, ")")
            }
        }
    }

    /// A match: its arms, and a catch-all where every one of them can fail.
    fn match_expr(&mut self, m: &uni::ExprMatch, mode: Mode) -> fmt::Result {
        write!(self.out, "match ")?;
        self.match_scrutinee(m, mode)?;
        writeln!(self.out, " {{")?;
        self.out.indent();
        for case in &m.cases {
            self.match_case(case, mode)?;
        }

        // A catch-all no value can reach is one rustc warns on.
        if m.refutable() {
            writeln!(self.out, "_ => None,")?;
        }

        self.out.dedent();
        write!(self.out, "}}")?;
        if mode == Mode::Exec {
            write!(self.out, "?")?;
        }
        Ok(())
    }

    /// A match scrutinee, read to its raw value where the arms test bit
    /// literals.
    fn match_scrutinee(&mut self, m: &uni::ExprMatch, mode: Mode) -> fmt::Result {
        self.expr(&m.scrutinee, mode)?;
        let scrutinee_is_bits = m
            .cases
            .iter()
            .any(|c| matches!(c.pattern, uni::Pattern::BitsLit(_)));
        if scrutinee_is_bits {
            write!(self.out, "{}", value_read(mode))?;
        }
        Ok(())
    }

    /// One arm: what it matches, then the block it runs.
    fn match_case(&mut self, case: &uni::MatchCase, mode: Mode) -> fmt::Result {
        self.pattern(&case.pattern)?;
        write!(self.out, " => ")?;

        // An arm binding nothing is its value, so it stays on the one line.
        if case.body.lets.is_empty() {
            write!(self.out, "Some(")?;
            self.expr(&case.body.value, mode)?;
            return writeln!(self.out, "),");
        }

        writeln!(self.out, "{{")?;
        self.out.indent();
        self.body(&case.body, mode)?;
        self.out.dedent();
        writeln!(self.out, "}},")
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
                    // Field shorthand when the pattern binds the field's own
                    // name.
                    match &field.pattern {
                        uni::Pattern::Var(name) if *name == field.name => {
                            write!(self.out, "{name}")?;
                        }
                        pattern => {
                            write!(self.out, "{}: ", field.name)?;
                            self.pattern(pattern)?;
                        }
                    }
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
}

/// How a bidsl type is spelled in Rust.
///
/// The counterpart of `Display for Type`, which spells the same types as bidsl
/// source. A type has two renderings, so neither can be the type's own.
fn ty(t: &types::Type) -> String {
    match t {
        types::Type::Bits(n) => format!("b{n}"),
        types::Type::Bounded(b) => format!("U{}Max<{}>", b.backing.bits(), b.max),
        types::Type::Named(name) => name.to_string(),
        types::Type::Tuple(elems) => {
            let elems: Vec<String> = elems.iter().map(ty).collect();
            format!("({})", elems.join(", "))
        }
    }
}

/// A parameter list, as a signature carries it.
fn params(params: &[uni::FuncParam]) -> String {
    params
        .iter()
        .map(|p| format!("{}: {}", p.name, ty(&p.ty)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The names a parameter list binds, as a call passes them.
fn args(params: &[uni::FuncParam]) -> String {
    params
        .iter()
        .map(|p| p.name.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The constructor that wraps a raw bit-literal into its `bN` slot.
fn from_bits_ctor(mode: Mode) -> &'static str {
    match mode {
        Mode::Spec => "spec_from_bits",
        Mode::Exec => "from_bits",
    }
}

/// The accessor that reads a `bN`'s raw value.
fn value_read(mode: Mode) -> &'static str {
    match mode {
        Mode::Spec => "@",
        Mode::Exec => ".value()",
    }
}
