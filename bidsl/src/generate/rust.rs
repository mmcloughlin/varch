//! Writing a single bidsl module as Verus-checked Rust.

use std::fmt::{self, Write};

use heck::ToUpperCamelCase;
use strum::VariantArray;

use crate::bi::{Dir, Side};
use crate::derive::{self, Cite, Law, RefinedFact};
use crate::diag::Error;
use crate::generate::{GENERATED_HEADER, Imports};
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

/// How a body names the mappings it calls.
///
/// A law cites a trait method on the callee's type, so a body a law is proved
/// about has to reach its callees the same way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spelling {
    /// By the free function pair.
    Free,
    /// By a trait method on the callee's type, where bidsl writes one for it.
    Trait,
}

/// Writes one module of a generated crate.
#[derive(Debug)]
pub(crate) struct Writer<'a, W: Write> {
    out: Printer<W>,
    imports: &'a Imports,
}

impl<'a, W: Write> Writer<'a, W> {
    pub(crate) fn new(writer: W, imports: &'a Imports) -> Self {
        Self {
            out: Printer::new(writer),
            imports,
        }
    }

    /// Write one bidsl module as a complete Rust module.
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
        // The traits the type standing for a mapping carries, so a module of
        // declarations alone does not import them.
        if file.decls.iter().any(has_mapping_type) {
            writeln!(self.out, "use bidir::mapping::{{{}}};", mapping_traits())?;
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
                bi::DeclKind::Mapping(m) => self.mapping(program, m)?,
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

    /// A mapping as its two directions, the type standing for it, and the
    /// laws it satisfies.
    fn mapping(&mut self, program: &Program, mapping: &bi::DeclMapping) -> Result<(), Error> {
        let fns = project::directions(program, mapping)?;
        let properties = derive::properties(mapping)?;

        self.spec_func(&fns.forward)?;
        writeln!(self.out)?;
        self.exec_func(&fns.forward)?;
        writeln!(self.out)?;
        self.spec_func(&fns.backward)?;
        writeln!(self.out)?;
        self.exec_func(&fns.backward)?;
        writeln!(self.out)?;
        self.mapping_type(mapping, &properties, &fns)?;
        writeln!(self.out)?;
        self.laws(program, mapping, &properties)?;
        Ok(())
    }

    /// The mapping as a type, and the two traits its directions satisfy.
    fn mapping_type(
        &mut self,
        mapping: &bi::DeclMapping,
        properties: &derive::Properties,
        fns: &bi::Directions<uni::DeclFunc>,
    ) -> fmt::Result {
        let name = mapping_type_name(&mapping.name);
        writeln!(self.out, "#[derive(Debug)]")?;
        writeln!(self.out, "pub struct {name};")?;
        writeln!(self.out)?;

        writeln!(self.out, "impl SpecMapping for {name} {{")?;
        self.out.indent();
        writeln!(self.out, "type Left = {};", ty(&mapping.params.left.ty))?;
        writeln!(self.out)?;
        writeln!(self.out, "type Right = {};", ty(&mapping.params.right.ty))?;
        writeln!(self.out)?;
        self.trait_func(&fns.forward, Dir::Forward, Mode::Spec)?;
        writeln!(self.out)?;
        self.trait_func(&fns.backward, Dir::Backward, Mode::Spec)?;
        for side in Side::both() {
            self.preferred(mapping, properties, side)?;
        }
        self.out.dedent();
        writeln!(self.out, "}}")?;
        writeln!(self.out)?;

        writeln!(self.out, "impl Mapping for {name} {{")?;
        self.out.indent();
        self.trait_func(&fns.forward, Dir::Forward, Mode::Exec)?;
        writeln!(self.out)?;
        self.trait_func(&fns.backward, Dir::Backward, Mode::Exec)?;
        self.out.dedent();
        writeln!(self.out, "}}")
    }

    /// What the values an end prefers satisfy, where its clauses fix
    /// anything about them.
    ///
    /// An end fixing nothing leaves the trait's predicate, which every
    /// well-formed value there satisfies.
    fn preferred(
        &mut self,
        mapping: &bi::DeclMapping,
        properties: &derive::Properties,
        side: Side,
    ) -> fmt::Result {
        let conds = properties.preferred(side);
        if conds.is_empty() {
            return Ok(());
        }
        let param = mapping.params.on(side);
        writeln!(self.out)?;
        writeln!(
            self.out,
            "open spec fn preferred_{side}({}: {}) -> bool {{",
            param.name,
            ty(&param.ty),
        )?;
        self.out.indent();
        for cond in conds {
            if conds.len() > 1 {
                write!(self.out, "&&& ")?;
            }
            self.cond(&param.name, cond)?;
        }
        self.out.dedent();
        writeln!(self.out, "}}")
    }

    /// One condition, as the equality it states.
    fn cond(&mut self, subject: &Ident, cond: &derive::Cond) -> fmt::Result {
        let derive::Cond::Equals(defaulted) = cond;
        match &defaulted.value.x {
            // A refined position is fixed by the bits it holds.
            bi::ExprKind::BitsLit(lit) => {
                writeln!(self.out, "{subject}{}@ == {lit}", defaulted.at)
            }
            bi::ExprKind::Var(name) => writeln!(self.out, "{subject}{} == {name}", defaulted.at),
            bi::ExprKind::Variant(v) => writeln!(
                self.out,
                "{subject}{} == {}::{}",
                defaulted.at, v.enum_name, v.variant,
            ),
        }
    }

    /// One direction as the trait method it implements.
    ///
    /// The trait's `returns` clause relates the two, so neither carries one of
    /// its own.
    fn trait_func(&mut self, func: &uni::DeclFunc, dir: Dir, mode: Mode) -> fmt::Result {
        writeln!(
            self.out,
            "{} {}({}) -> Option<{}> {{",
            match mode {
                Mode::Spec => "closed spec fn",
                Mode::Exec => "fn",
            },
            trait_method(dir, mode),
            params(&func.params),
            ty(&func.ret),
        )?;
        self.out.indent();
        self.body(&func.body, mode, Spelling::Trait)?;
        self.out.dedent();
        writeln!(self.out, "}}")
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
        self.body(&func.body, Mode::Spec, Spelling::Free)?;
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
        self.body(&func.body, Mode::Exec, Spelling::Free)?;
        self.out.dedent();
        writeln!(self.out, "}}")
    }

    // Laws.

    /// The laws the mapping's type satisfies.
    fn laws(
        &mut self,
        program: &Program,
        mapping: &bi::DeclMapping,
        properties: &derive::Properties,
    ) -> fmt::Result {
        for (index, law) in Law::VARIANTS.iter().enumerate() {
            if index > 0 {
                writeln!(self.out)?;
            }
            self.law(program, mapping, properties, *law)?;
        }
        Ok(())
    }

    /// One law, and the facts its body leans on.
    fn law(
        &mut self,
        program: &Program,
        mapping: &bi::DeclMapping,
        properties: &derive::Properties,
        law: Law,
    ) -> fmt::Result {
        let subject = mapping.params.on(law.subject());
        writeln!(
            self.out,
            "impl {} for {} {{",
            law_trait(law),
            mapping_type_name(&mapping.name),
        )?;
        self.out.indent();
        writeln!(
            self.out,
            "proof fn {law}({}: {}) {{",
            subject.name,
            ty(&subject.ty),
        )?;
        self.out.indent();
        let cites = properties.cites(law);
        if cites.iter().any(|cite| is_opaque(program, cite)) {
            self.runtime_facts()?;
        }
        for cite in cites.iter().filter(|cite| !is_opaque(program, cite)) {
            self.cite(mapping, law, cite)?;
        }
        self.out.dedent();
        writeln!(self.out, "}}")?;
        self.out.dedent();
        writeln!(self.out, "}}")
    }

    /// The refinement's facts, for a body holding one bidsl cannot cite.
    ///
    /// A mapping bidsl defines seals its obligation behind a law this body
    /// cites by name. One defined elsewhere states no law at all, so what it
    /// owes its caller is not derivable here and the body takes the
    /// refinement's facts whole rather than the ones the callee needs.
    fn runtime_facts(&mut self) -> fmt::Result {
        let Some(builtins) = &self.imports.builtins else {
            return Ok(());
        };
        writeln!(self.out, "broadcast use {builtins}::group_umax_lemmas;")
    }

    /// One fact a law body leans on, as the call that establishes it.
    ///
    /// A citation names the parameter the law takes and reaches into it at the
    /// position the derivation gives on that same end.
    fn cite(&mut self, mapping: &bi::DeclMapping, law: Law, cite: &Cite) -> fmt::Result {
        let subject = &mapping.params.on(law.subject()).name;
        match cite {
            Cite::CalleeLaw {
                mapping: callee,
                at,
            } => writeln!(
                self.out,
                "{}::{law}({subject}{});",
                mapping_type_name(callee),
                at.on(law.subject()),
            ),
            Cite::Refined(RefinedFact::ViewOfLiteral(literal)) => writeln!(
                self.out,
                "b{}::lemma_view_of_from_bits({});",
                literal.lit.width(),
                literal.lit,
            ),
            Cite::Refined(RefinedFact::LiteralOfView(at)) => {
                writeln!(self.out, "{subject}{at}.lemma_from_bits_of_view();")
            }
        }
    }

    // Function bodies.

    /// A block: its bindings, then the value it builds.
    fn body(&mut self, block: &uni::Block, mode: Mode, spelling: Spelling) -> fmt::Result {
        match mode {
            Mode::Spec => self.spec_body(block, spelling),
            Mode::Exec => self.exec_body(block, spelling),
        }
    }

    /// Spec mode: a fallible binding becomes a match on `Option` nested around
    /// everything after it, so the whole block is one expression.
    fn spec_body(&mut self, block: &uni::Block, spelling: Spelling) -> fmt::Result {
        let mut open_matches: u32 = 0;

        for binding in &block.lets {
            if binding.value.is_fallible() {
                write!(self.out, "match ")?;
                self.expr(&binding.value, Mode::Spec, spelling)?;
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
                self.expr(&binding.value, Mode::Spec, spelling)?;
                writeln!(self.out, ";")?;
            }
        }

        write!(self.out, "Some(")?;
        self.expr(&block.value, Mode::Spec, spelling)?;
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

    fn exec_body(&mut self, block: &uni::Block, spelling: Spelling) -> fmt::Result {
        for binding in &block.lets {
            write!(self.out, "let ")?;
            self.pattern(&binding.pattern)?;
            write!(self.out, " = ")?;
            self.expr(&binding.value, Mode::Exec, spelling)?;
            writeln!(self.out, ";")?;
        }
        write!(self.out, "Some(")?;
        self.expr(&block.value, Mode::Exec, spelling)?;
        writeln!(self.out, ")")
    }

    // Expressions and patterns.

    fn expr(&mut self, expr: &uni::Expr, mode: Mode, spelling: Spelling) -> fmt::Result {
        match expr {
            uni::Expr::Var(name) => write!(self.out, "{name}"),
            uni::Expr::BitsLit(b) => {
                write!(self.out, "b{}::{}({b})", b.width(), from_bits_ctor(mode))
            }
            uni::Expr::Variant(v) => write!(self.out, "{}::{}", v.enum_name, v.variant),
            uni::Expr::Call(c) => {
                write!(self.out, "{}(", called(c, mode, spelling))?;
                for (i, arg) in c.args.iter().enumerate() {
                    if i > 0 {
                        write!(self.out, ", ")?;
                    }
                    self.expr(arg, mode, spelling)?;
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
                            self.expr(value, mode, spelling)?;
                        }
                    }
                }
                write!(self.out, " }}")
            }
            uni::Expr::Field(fa) => {
                self.expr(&fa.expr, mode, spelling)?;
                write!(self.out, ".{}", fa.name)
            }
            uni::Expr::Match(m) => self.match_expr(m, mode, spelling),
            uni::Expr::Tuple(elems) => {
                write!(self.out, "(")?;
                for (i, elem) in elems.iter().enumerate() {
                    if i > 0 {
                        write!(self.out, ", ")?;
                    }
                    self.expr(elem, mode, spelling)?;
                }
                write!(self.out, ")")
            }
        }
    }

    /// A match: its arms, and a catch-all where every one of them can fail.
    fn match_expr(&mut self, m: &uni::ExprMatch, mode: Mode, spelling: Spelling) -> fmt::Result {
        write!(self.out, "match ")?;
        self.match_scrutinee(m, mode, spelling)?;
        writeln!(self.out, " {{")?;
        self.out.indent();
        for case in &m.cases {
            self.match_case(case, mode, spelling)?;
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
    fn match_scrutinee(
        &mut self,
        m: &uni::ExprMatch,
        mode: Mode,
        spelling: Spelling,
    ) -> fmt::Result {
        self.expr(&m.scrutinee, mode, spelling)?;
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
    fn match_case(&mut self, case: &uni::MatchCase, mode: Mode, spelling: Spelling) -> fmt::Result {
        self.pattern(&case.pattern)?;
        write!(self.out, " => ")?;

        // An arm binding nothing is its value, so it stays on the one line.
        if case.body.lets.is_empty() {
            write!(self.out, "Some(")?;
            self.expr(&case.body.value, mode, spelling)?;
            return writeln!(self.out, "),");
        }

        writeln!(self.out, "{{")?;
        self.out.indent();
        self.body(&case.body, mode, spelling)?;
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

/// Reports whether the declaration is a mapping bidsl writes a type for.
fn has_mapping_type(decl: &bi::Decl) -> bool {
    decl.x.defined_mapping().is_some()
}

/// The trait carrying `law`.
///
/// `bidir` names each of them for the property in camel case, so the two stay
/// in step without a table to keep.
fn law_trait(law: Law) -> String {
    law.to_string().to_upper_camel_case()
}

/// The `bidir` traits a mapping's type is written against, in import order.
fn mapping_traits() -> String {
    let mut traits: Vec<String> = Law::VARIANTS.iter().copied().map(law_trait).collect();
    traits.push("Mapping".to_string());
    traits.push("SpecMapping".to_string());
    traits.sort();
    traits.join(", ")
}

/// Reports whether bidsl can say what establishes the fact.
///
/// It cannot for a call to a mapping defined elsewhere, which states no law to
/// name.
fn is_opaque(program: &Program, cite: &Cite) -> bool {
    match cite {
        Cite::CalleeLaw { mapping, .. } => program.is_extern(mapping.as_str()),
        Cite::Refined(_) => false,
    }
}

/// The type standing for the mapping `name`.
fn mapping_type_name(name: &Ident) -> String {
    name.as_str().to_upper_camel_case()
}

/// The trait method a direction runs.
fn trait_method(dir: Dir, mode: Mode) -> &'static str {
    match (mode, dir) {
        (Mode::Spec, Dir::Forward) => "spec_forward",
        (Mode::Spec, Dir::Backward) => "spec_back",
        (Mode::Exec, Dir::Forward) => "forward",
        (Mode::Exec, Dir::Backward) => "back",
    }
}

/// What a call names, in the spelling the body it sits in is written under.
///
/// A mapping defined outside bidsl has no type standing for it, so a call to
/// one keeps its function name under either spelling.
fn called(c: &uni::ExprCall, mode: Mode, spelling: Spelling) -> String {
    if spelling == Spelling::Trait && c.callee == uni::Callee::Defined {
        return format!(
            "{}::{}",
            mapping_type_name(&c.mapping),
            trait_method(c.dir, mode),
        );
    }
    let prefix = if mode == Mode::Spec { "spec_" } else { "" };
    format!("{prefix}{}", c.dir.function_name(&c.mapping))
}

/// A bidsl type as its Rust representation.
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
