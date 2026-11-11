//! Emitting a single bidsl module as Verus-checked Rust.

use std::collections::BTreeSet;
use std::fmt::{self, Write};

use heck::ToUpperCamelCase;
use strum::VariantArray;

use crate::bi::{Dir, Side};
use crate::derive::{self, Arm, CalleeLaw, Law, RefinedFact};
use crate::diag::{Error, fail};
use crate::generate::{GENERATED_HEADER, Imports};
use crate::print::Printer;
use crate::program::Program;
use crate::source::{FileId, Ident, Pos};
use crate::{bi, project, types, uni};

/// The derives every generated type carries.
///
/// A generated type is composed of primitives, other generated types and
/// extern types, all of them `Copy`, so it is `Copy` too.
const DERIVES: &str = "#[derive(Clone, Copy, Debug, PartialEq, Eq)]";

/// Which of a mapping's two functions is being written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Spec,
    Exec,
}

/// Emits one module of a generated crate.
#[derive(Debug)]
pub(crate) struct Emitter<'a, W: Write> {
    out: Printer<W>,
    program: &'a Program,
    imports: &'a Imports,
}

impl<'a, W: Write> Emitter<'a, W> {
    pub(crate) fn new(writer: W, program: &'a Program, imports: &'a Imports) -> Self {
        Self {
            out: Printer::new(writer),
            program,
            imports,
        }
    }

    /// Emit one bidsl module as a complete Rust module.
    pub(crate) fn module(&mut self, id: FileId) -> Result<(), Error> {
        let program = self.program;
        let file = program.module(id);
        check_prim_types(file)?;
        check_prim_maps(program, file)?;
        writeln!(self.out, "{GENERATED_HEADER}")?;
        writeln!(self.out, "#![allow(")?;
        writeln!(self.out, "    clippy::match_single_binding,")?;
        writeln!(self.out, "    unreachable_patterns,")?;
        writeln!(self.out, "    reason = \"bidsl-generated code\"")?;
        writeln!(self.out, ")]")?;
        writeln!(self.out, "#![allow(")?;
        writeln!(self.out, "    unused_imports,")?;
        writeln!(
            self.out,
            "    reason = \"every law trait is imported whether or not the module uses it\""
        )?;
        writeln!(self.out, ")]")?;
        writeln!(self.out, "#![allow(")?;
        writeln!(self.out, "    non_shorthand_field_patterns,")?;
        writeln!(
            self.out,
            "    reason = \"verus! writes out each shorthand field of a let pattern\""
        )?;
        writeln!(self.out, ")]")?;
        writeln!(self.out)?;
        writeln!(self.out, "use vstd::prelude::*;")?;
        let bidir = bidir_imports(file);
        if !bidir.is_empty() {
            writeln!(self.out, "use bidir::{{{}}};", bidir.join(", "))?;
        }
        for module in &self.imports.modules {
            writeln!(self.out, "use {module}::*;")?;
        }
        writeln!(self.out)?;

        // Assert that each extern mapping called here is an executable
        // bijection between the ends its header declares and is total on each
        // end marked total.
        let callees = derive::extern_callees(program, file)?;
        for callee in &callees {
            for side in Side::both() {
                let param = &callee.ends.on(side).param;
                check_prim_type(&param.name, &param.ty)?;
            }
            writeln!(
                self.out,
                "const _: () = bidir::assert_bijection::<{}, {}, {}>();",
                mapping_type_name(&callee.name),
                ty(&callee.ends.left.param.ty),
                ty(&callee.ends.right.param.ty),
            )?;
            if callee.ends.left.total {
                writeln!(
                    self.out,
                    "const _: () = bidir::assert_total_forward::<{}>();",
                    mapping_type_name(&callee.name),
                )?;
            }
            if callee.ends.right.total {
                writeln!(
                    self.out,
                    "const _: () = bidir::assert_total_backward::<{}>();",
                    mapping_type_name(&callee.name),
                )?;
            }
        }
        if !callees.is_empty() {
            writeln!(self.out)?;
        }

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
                bi::DeclKind::ExternType(_) | bi::DeclKind::ExternMapping(_) => {}
            }
        }

        writeln!(self.out)?;
        writeln!(self.out, "}} // verus!")?;
        Ok(())
    }

    // Declarations.

    fn struct_def(&mut self, s: &types::DeclStruct) -> fmt::Result {
        writeln!(self.out, "{DERIVES}")?;
        writeln!(self.out, "pub struct {} {{", s.name)?;
        for field in &s.fields {
            writeln!(self.out, "    pub {}: {},", field.name, ty(&field.ty))?;
        }
        writeln!(self.out, "}}")?;
        writeln!(self.out)?;
        self.well_formed(&s.name, &s.fields)
    }

    fn enum_def(&mut self, e: &types::DeclEnum) -> fmt::Result {
        writeln!(self.out, "{DERIVES}")?;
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
    fn mapping(&mut self, mapping: &bi::DeclMapping) -> Result<(), Error> {
        let fns = project::directions(self.program, mapping)?;
        let properties = derive::properties(self.program, mapping)?;

        self.mapping_type(mapping, &properties, &fns)?;
        writeln!(self.out)?;
        self.laws(mapping, &properties)?;
        Ok(())
    }

    /// The mapping as a type, and the two traits its directions satisfy.
    fn mapping_type(
        &mut self,
        mapping: &bi::DeclMapping,
        properties: &derive::Properties,
        fns: &bi::Directions<uni::DeclFunc>,
    ) -> Result<(), Error> {
        let name = mapping_type_name(&mapping.sig.name);
        writeln!(self.out, "#[derive(Debug)]")?;
        writeln!(self.out, "pub struct {name};")?;
        writeln!(self.out)?;

        writeln!(self.out, "impl SpecMapping for {name} {{")?;
        self.out.indent();
        writeln!(
            self.out,
            "type Left = {};",
            ty(&mapping.sig.ends.left.param.ty)
        )?;
        writeln!(self.out)?;
        writeln!(
            self.out,
            "type Right = {};",
            ty(&mapping.sig.ends.right.param.ty)
        )?;
        writeln!(self.out)?;
        self.trait_func(&name, &fns.forward, Dir::Forward, Mode::Spec)?;
        writeln!(self.out)?;
        self.trait_func(&name, &fns.backward, Dir::Backward, Mode::Spec)?;
        for side in Side::both() {
            self.preferred(mapping, properties, side)?;
        }
        self.out.dedent();
        writeln!(self.out, "}}")?;
        writeln!(self.out)?;

        writeln!(self.out, "impl Mapping for {name} {{")?;
        self.out.indent();
        self.trait_func(&name, &fns.forward, Dir::Forward, Mode::Exec)?;
        writeln!(self.out)?;
        self.trait_func(&name, &fns.backward, Dir::Backward, Mode::Exec)?;
        self.out.dedent();
        writeln!(self.out, "}}")?;
        Ok(())
    }

    /// What the values an end prefers satisfy, clause by clause, where its
    /// clauses fix anything about them.
    ///
    /// An end fixing nothing leaves the trait's predicate, which every
    /// well-formed value there satisfies.
    fn preferred(
        &mut self,
        mapping: &bi::DeclMapping,
        properties: &derive::Properties,
        side: Side,
    ) -> Result<(), Error> {
        let arms = properties.preferred(side);
        if arms.is_empty() {
            return Ok(());
        }
        let param = &mapping.sig.ends.on(side).param;
        writeln!(self.out)?;
        writeln!(
            self.out,
            "open spec fn preferred_{side}({}: {}) -> bool {{",
            param.name,
            ty(&param.ty),
        )?;
        self.out.indent();
        let patterns = arm_patterns(arms);
        self.match_head(&param.name, &param.ty, &patterns)?;
        for (pattern, arm) in patterns.iter().zip(arms) {
            self.pattern(pattern)?;
            writeln!(self.out, " => {{")?;
            self.out.indent();
            if arm.items.is_empty() {
                writeln!(self.out, "true")?;
            }
            for cond in &arm.items {
                if arm.items.len() > 1 {
                    write!(self.out, "&&& ")?;
                }
                self.cond(&param.name, cond)?;
            }
            self.out.dedent();
            writeln!(self.out, "}},")?;
        }

        // Prefer any value no clause matches, as the trait does by default.
        if patterns.iter().all(uni::Pattern::refutable) {
            writeln!(self.out, "_ => true,")?;
        }

        self.out.dedent();
        writeln!(self.out, "}}")?;
        self.out.dedent();
        writeln!(self.out, "}}")?;
        Ok(())
    }

    /// One condition, as the predicate it states.
    fn cond(&mut self, subject: &Ident, cond: &derive::Cond) -> Result<(), Error> {
        match cond {
            derive::Cond::Equals(defaulted) => {
                // A refined position is fixed by the bits it holds rather than
                // by the value holding them.
                let read = match &defaulted.value.x {
                    bi::ExprKind::BitsLit(_) => "@",
                    bi::ExprKind::Var(_) | bi::ExprKind::Variant(_) => "",
                };
                writeln!(
                    self.out,
                    "{subject}{}{read} == {}",
                    defaulted.at, defaulted.value.x,
                )?;
            }
            derive::Cond::Callee(callee) => {
                let run = CalleeImpl::new(&callee.callee)?;
                write!(self.out, "{}::preferred_{}(", run.ty, run.side(callee.side))?;
                self.expr(&project::arg_expr(&callee.value)?, Mode::Spec)?;
                writeln!(self.out, ")")?;
            }
        }
        Ok(())
    }

    /// One direction as the trait method it implements.
    ///
    /// The trait's `returns` clause relates the two, so neither carries one of
    /// its own. That clause is also why the executable direction opens by
    /// revealing the specification it is claimed to compute.
    ///
    /// A direction's specification is published but not unfolded: a proof that
    /// needs the body reveals it, and one that reasons from the laws alone
    /// never carries it.
    fn trait_func(
        &mut self,
        name: &str,
        func: &uni::DeclFunc,
        dir: Dir,
        mode: Mode,
    ) -> Result<(), Error> {
        if mode == Mode::Spec {
            writeln!(self.out, "#[verifier::opaque]")?;
        }
        writeln!(
            self.out,
            "{} {}({}) -> Option<{}> {{",
            match mode {
                Mode::Spec => "open spec fn",
                Mode::Exec => "fn",
            },
            trait_method(dir, mode),
            params(&func.params),
            ty(&func.ret),
        )?;
        self.out.indent();
        if mode == Mode::Exec {
            self.reveal(name, dir)?;
        }
        self.body(&func.body, mode)?;
        self.out.dedent();
        writeln!(self.out, "}}")?;
        Ok(())
    }

    // Laws.

    /// The laws the mapping's type satisfies.
    fn laws(
        &mut self,
        mapping: &bi::DeclMapping,
        properties: &derive::Properties,
    ) -> Result<(), Error> {
        for (index, body) in properties.bodies().iter().enumerate() {
            if index > 0 {
                writeln!(self.out)?;
            }
            self.law(mapping, body)?;
        }
        Ok(())
    }

    /// The impl proving the mapping's type satisfies one law.
    fn law(&mut self, mapping: &bi::DeclMapping, body: &derive::LawBody) -> Result<(), Error> {
        let law = body.law;
        let subject = &mapping.sig.ends.on(law.subject()).param;
        writeln!(
            self.out,
            "impl {} for {} {{",
            law_trait(law),
            mapping_type_name(&mapping.sig.name),
        )?;
        self.out.indent();
        writeln!(
            self.out,
            "proof fn {law}({}: {}) {{",
            subject.name,
            ty(&subject.ty),
        )?;
        self.out.indent();
        for dir in law.directions() {
            self.reveal(&mapping_type_name(&mapping.sig.name), *dir)?;
        }
        for fact in &body.facts {
            self.fact(mapping, body.law, fact)?;
        }
        if !body.arms.is_empty() {
            self.arms(subject, &body.arms)?;
        }
        self.out.dedent();
        writeln!(self.out, "}}")?;
        self.out.dedent();
        writeln!(self.out, "}}")?;
        Ok(())
    }

    /// Unfold one of the mapping's own directions for the body that follows.
    ///
    /// A callee's direction is never revealed, because a law cites the
    /// callee's same law and that relates the two directions without either
    /// body. The universal call syntax is what names a trait method.
    fn reveal(&mut self, name: &str, dir: Dir) -> fmt::Result {
        writeln!(
            self.out,
            "reveal(<{name} as SpecMapping>::{});",
            trait_method(dir, Mode::Spec),
        )
    }

    /// Cite a fact about a refined value, in the body of `mapping`'s `law`.
    fn fact(
        &mut self,
        mapping: &bi::DeclMapping,
        law: Law,
        fact: &RefinedFact,
    ) -> Result<(), Error> {
        let ends = &mapping.sig.ends;
        match fact {
            RefinedFact::ViewOfLiteral(literal) => {
                let position = literal
                    .at
                    .ty_in(self.program, &ends.on(law.builds()).param)?;
                writeln!(
                    self.out,
                    "{}::lemma_view_of_new({});",
                    type_path(position),
                    literal.lit,
                )?;
            }
            RefinedFact::ValueOfView(at) => {
                let subject = &ends.on(law.subject()).param.name;
                writeln!(self.out, "{subject}{at}.lemma_new_of_view();")?;
            }
        }
        Ok(())
    }

    /// Cite each clause's callees, in a match that binds the clause's names.
    fn arms(&mut self, subject: &bi::MappingParam, arms: &[Arm<CalleeLaw>]) -> Result<(), Error> {
        let patterns = arm_patterns(arms);
        self.match_head(&subject.name, &subject.ty, &patterns)?;
        for (pattern, arm) in patterns.iter().zip(arms) {
            self.pattern(pattern)?;
            writeln!(self.out, " => {{")?;
            self.out.indent();
            for cite in &arm.items {
                self.callee_law(cite)?;
            }
            self.out.dedent();
            writeln!(self.out, "}},")?;
        }

        // A catch-all no value can reach is one rustc warns on.
        if patterns.iter().all(uni::Pattern::refutable) {
            writeln!(self.out, "_ => {{}},")?;
        }

        self.out.dedent();
        writeln!(self.out, "}}")?;
        Ok(())
    }

    /// Cite a callee's law.
    fn callee_law(&mut self, cite: &CalleeLaw) -> Result<(), Error> {
        let run = CalleeImpl::new(&cite.callee)?;
        write!(self.out, "{}::{}(", run.ty, run.law(cite.law))?;
        self.expr(&project::arg_expr(&cite.value)?, Mode::Spec)?;
        writeln!(self.out, ");")?;
        Ok(())
    }

    /// Open a match on `subject`, of type `ty`.
    fn match_head(
        &mut self,
        subject: &Ident,
        ty: &types::Type,
        patterns: &[uni::Pattern],
    ) -> fmt::Result {
        let patterns: Vec<&uni::Pattern> = patterns.iter().collect();
        let scrutinee = scrutinee(&subject.to_string(), ty, &patterns, Mode::Spec);
        writeln!(self.out, "match {scrutinee} {{")?;
        self.out.indent();
        Ok(())
    }

    // Function bodies.

    /// A block: its bindings, then the value it builds.
    fn body(&mut self, block: &uni::Block, mode: Mode) -> Result<(), Error> {
        match mode {
            Mode::Spec => self.spec_body(block),
            Mode::Exec => self.exec_body(block),
        }
    }

    /// Spec mode: a fallible binding becomes a match on `Option` nested around
    /// everything after it, so the whole block is one expression.
    fn spec_body(&mut self, block: &uni::Block) -> Result<(), Error> {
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

    fn exec_body(&mut self, block: &uni::Block) -> Result<(), Error> {
        for binding in &block.lets {
            write!(self.out, "let ")?;
            self.pattern(&binding.pattern)?;
            write!(self.out, " = ")?;
            self.expr(&binding.value, Mode::Exec)?;
            writeln!(self.out, ";")?;
        }
        write!(self.out, "Some(")?;
        self.expr(&block.value, Mode::Exec)?;
        writeln!(self.out, ")")?;
        Ok(())
    }

    // Expressions and patterns.

    fn expr(&mut self, expr: &uni::Expr, mode: Mode) -> Result<(), Error> {
        match expr {
            uni::Expr::Var(name) => write!(self.out, "{name}")?,
            uni::Expr::BitsLit(literal) => {
                let (path, lit) = (type_path(&literal.ty), &literal.lit);
                match mode {
                    Mode::Spec => write!(self.out, "{path}::spec_new({lit}).unwrap()")?,
                    Mode::Exec => write!(self.out, "{path}::new({lit})?")?,
                }
            }
            uni::Expr::Variant(v) => write!(self.out, "{v}")?,
            uni::Expr::Call(c) => {
                write!(self.out, "{}(", called(c, mode)?)?;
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
                write!(self.out, " }}")?;
            }
            uni::Expr::Field(fa) => {
                self.expr(&fa.expr, mode)?;
                write!(self.out, ".{}", fa.name)?;
            }
            uni::Expr::Match(m) => self.match_expr(m, mode)?,
            uni::Expr::Tuple(elems) => {
                write!(self.out, "(")?;
                for (i, elem) in elems.iter().enumerate() {
                    if i > 0 {
                        write!(self.out, ", ")?;
                    }
                    self.expr(elem, mode)?;
                }
                write!(self.out, ")")?;
            }
        }
        Ok(())
    }

    /// A match: its arms, and a catch-all where every one of them can fail.
    fn match_expr(&mut self, m: &uni::ExprMatch, mode: Mode) -> Result<(), Error> {
        let patterns: Vec<&uni::Pattern> = m.cases.iter().map(|case| &case.pattern).collect();
        let subject = &m.scrutinee;
        let scrutinee = scrutinee(&subject.name.to_string(), &subject.ty, &patterns, mode);
        writeln!(self.out, "match {scrutinee} {{")?;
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

    /// One arm: what it matches, then the block it runs.
    fn match_case(&mut self, case: &uni::MatchCase, mode: Mode) -> Result<(), Error> {
        self.pattern(&case.pattern)?;
        write!(self.out, " => ")?;

        // An arm binding nothing is its value, so it stays on the one line.
        if case.body.lets.is_empty() {
            write!(self.out, "Some(")?;
            self.expr(&case.body.value, mode)?;
            writeln!(self.out, "),")?;
            return Ok(());
        }

        writeln!(self.out, "{{")?;
        self.out.indent();
        self.body(&case.body, mode)?;
        self.out.dedent();
        writeln!(self.out, "}},")?;
        Ok(())
    }

    fn pattern(&mut self, pat: &uni::Pattern) -> fmt::Result {
        match pat {
            uni::Pattern::Wildcard => write!(self.out, "_"),
            uni::Pattern::Var(name) => write!(self.out, "{name}"),
            uni::Pattern::BitsLit(lit) => write!(self.out, "{lit}"),
            uni::Pattern::Variant(v) => write!(self.out, "{v}"),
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

/// The pattern each arm matches.
fn arm_patterns<T>(arms: &[Arm<T>]) -> Vec<uni::Pattern> {
    arms.iter()
        .map(|arm| project::value_pattern(&arm.pattern))
        .collect()
}

/// The expression a match on `subject` tests its arms against.
///
/// A bits value is a struct, but a bit literal is an integer, so where an
/// arm tests bits against a literal, the match reads their raw value:
/// `option@` in spec, `option.value()` in exec. A tuple is written as its
/// elements so that each is read on its own: arms like `(0b0, 0b1)` match
/// `(option.0@, option.1@)`.
fn scrutinee(subject: &str, ty: &types::Type, patterns: &[&uni::Pattern], mode: Mode) -> String {
    match ty {
        types::Type::Tuple(elems) => {
            let elements: Vec<String> = elems
                .iter()
                .enumerate()
                .map(|(i, elem)| {
                    let subject = format!("{subject}.{i}");
                    scrutinee(&subject, elem, &element_patterns(patterns, i), mode)
                })
                .collect();
            format!("({})", elements.join(", "))
        }
        types::Type::Int(_) | types::Type::Refined(_) => {
            if patterns
                .iter()
                .any(|pattern| matches!(pattern, uni::Pattern::BitsLit(_)))
            {
                format!("{subject}{}", value_read(mode))
            } else {
                subject.to_string()
            }
        }
        types::Type::Named(_) => subject.to_string(),
    }
}

/// Element `i` of each tuple among `patterns`.
fn element_patterns<'p>(patterns: &[&'p uni::Pattern], i: usize) -> Vec<&'p uni::Pattern> {
    let mut elements = Vec::new();
    for &pattern in patterns {
        if let uni::Pattern::Tuple(elems) = pattern
            && let Some(elem) = elems.get(i)
        {
            elements.push(elem);
        }
    }
    elements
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

/// The `bidir` items a module depends on.
fn bidir_imports(file: &bi::File) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    if file.decls.iter().any(|decl| decl.x.is_type()) {
        items.push("WellFormed".to_string());
    }
    if file.decls.iter().any(has_mapping_type) {
        items.extend(Law::VARIANTS.iter().copied().map(law_trait));
        items.push("Mapping".to_string());
        items.push("SpecMapping".to_string());
    }
    items.sort();
    items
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

/// What a call names: the callee's mapping type and the method for the
/// direction.
///
/// The type is derived from the mapping's name, so a declaration bidsl does
/// not define is called through one its consumer supplies.
fn called(c: &uni::ExprCall, mode: Mode) -> Result<String, Error> {
    let run = CalleeImpl::new(&c.callee)?;
    Ok(format!(
        "{}::{}",
        run.ty,
        trait_method(run.dir(c.dir), mode)
    ))
}

/// The Rust mapping a call runs.
struct CalleeImpl {
    /// The type implementing the mapping.
    ty: String,
    /// Whether the call runs it from its right end to its left.
    flipped: bool,
}

impl CalleeImpl {
    /// What the call to `callee` runs.
    fn new(callee: &types::Callee) -> Result<Self, Error> {
        match callee {
            types::Callee::Mapping(name) => Ok(Self {
                ty: mapping_type_name(name),
                flipped: false,
            }),
            types::Callee::Arith(map) => {
                let Some(run) = Self::arith(map) else {
                    fail!(Pos::Unknown, "prim has no mapping for {map}");
                };
                Ok(run)
            }
        }
    }

    /// The mapping implementing an arithmetic map, if there is one.
    ///
    /// The call runs the map from its argument to its result, so the mapping
    /// is flipped where its value is the result.
    fn arith(map: &types::ArithMap) -> Option<Self> {
        match (&map.argument, &map.ops[..]) {
            (types::Argument::Int(argument), ops) => Self::operations(argument, ops, &map.result),
            (types::Argument::Tuple(fields), [types::Operation::Concat, ops @ ..]) => {
                let split = Split::new(fields)?;
                match ops {
                    [] => split.callee(&map.result),
                    ops => split.then(&Self::operations(&split.whole()?, ops, &map.result)?),
                }
            }
            (types::Argument::Tuple(_), _) => None,
        }
    }

    /// The `prim` mapping implementing `ops` from `argument` to `result`, if
    /// it has one.
    fn operations(
        argument: &types::Int,
        ops: &[types::Operation],
        result: &types::Int,
    ) -> Option<Self> {
        // Take the end holding the value, the one holding its index or field,
        // and the type prim spells the mapping between them as.
        let (value, index, flipped, ty) =
            if let Some((types::Operation::Cast(types::Cast::Signed), rest)) = ops.split_first()
                && preserve_order(rest)
            {
                // A field cast to signed, then operations keeping the order.
                (result, argument, true, signed_repr_ty(result)?)
            } else if !preserve_order(ops) {
                return None;
            } else if result.refinement() == argument.refinement().indices() {
                // Operations keeping the order, from an integer to its index.
                (argument, result, false, repr_ty(argument)?)
            } else if argument.refinement() == result.refinement().indices() {
                // Operations keeping the order, from an index to its integer.
                (result, argument, true, repr_ty(result)?)
            } else {
                return None;
            };

        // Check that end is declared in the integer prim holds it in, which
        // is the narrowest that fits.
        if index.backing() != types::BackingType::for_value(value.refinement().last_index) {
            return None;
        }

        // Check prim has a type for the value end.
        if !has_prim_type(value) {
            return None;
        }

        Some(Self { ty, flipped })
    }

    /// `dir` of the call, as a direction of the implementing type.
    fn dir(&self, dir: Dir) -> Dir {
        if self.flipped { dir.other() } else { dir }
    }

    /// `law` of the call, as a law of the implementing type.
    fn law(&self, law: Law) -> Law {
        if self.flipped { law.mirror() } else { law }
    }

    /// `side` of the call's callee, as a side of the implementing type.
    fn side(&self, side: Side) -> Side {
        if self.flipped { side.other() } else { side }
    }
}

/// The `prim` mapping between an integer and the index representing it.
///
/// An integer that is already its own index has none, and neither has a
/// signed one, which `prim` relates only to the field it is cast from.
fn repr_ty(int: &types::Int) -> Option<String> {
    let value = int.backing().to_string().to_uppercase();
    Some(match int.kind() {
        types::IntKind::Scaled { stride, last_index } => format!(
            "Scaled{value}In{}Repr::<{stride}, {last_index}>",
            index_ty(last_index),
        ),
        types::IntKind::Offset { min, last_index } => format!(
            "Offset{value}In{}Repr::<{min}, {last_index}>",
            index_ty(last_index),
        ),
        types::IntKind::Affine {
            min,
            stride,
            last_index,
        } => format!(
            "Affine{value}In{}Repr::<{min}, {stride}, {last_index}>",
            index_ty(last_index),
        ),
        types::IntKind::Bits(_) | types::IntKind::Bounded(_) | types::IntKind::Signed { .. } => {
            return None;
        }
    })
}

/// Reports whether every operation of `ops` keeps the values in their order.
fn preserve_order(ops: &[types::Operation]) -> bool {
    ops.iter().all(types::Operation::preserves_order)
}

/// The `prim` mapping between a signed integer and the field it is cast from.
fn signed_repr_ty(int: &types::Int) -> Option<String> {
    let types::IntKind::Signed { stride, last_index } = int.kind() else {
        return None;
    };
    let value = int.backing().to_string().to_uppercase();
    Some(format!(
        "Signed{value}In{}Repr::<{stride}, {last_index}>",
        index_ty(last_index),
    ))
}

/// The bitwise split mapping for two concrete bit widths.
///
/// The `prim` module provides a macro `define_split!` to define one per shape.
/// All required splits must be declared in the emitted crate's builtins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Split {
    high: u8,
    low: u8,
}

impl Split {
    /// The split mapping for the concatenation of `fields`.
    ///
    /// Returns `None` if the fields are not two whole bit fields.
    fn new(fields: &[types::Int]) -> Option<Self> {
        let [high, low] = fields else {
            return None;
        };
        let (types::IntKind::Bits(high), types::IntKind::Bits(low)) = (high.kind(), low.kind())
        else {
            return None;
        };
        Some(Self { high, low })
    }

    /// The split for the concatenation `map` starts with, if it concatenates
    /// two whole bit fields.
    fn concatenating(map: &types::ArithMap) -> Option<Self> {
        match (&map.argument, &map.ops[..]) {
            (types::Argument::Tuple(fields), [types::Operation::Concat, ..]) => Self::new(fields),
            (types::Argument::Int(_) | types::Argument::Tuple(_), _) => None,
        }
    }

    /// The split alone as a callee giving `result`.
    ///
    /// Returns `None` if `result` is not the whole bit field.
    fn callee(self, result: &types::Int) -> Option<CalleeImpl> {
        if self.whole()? == *result {
            Some(CalleeImpl {
                ty: self.type_name(),
                flipped: true,
            })
        } else {
            None
        }
    }

    /// Compose this concatenation with a sequence of operations on the whole
    /// bit field.
    fn then(self, ops: &CalleeImpl) -> Option<CalleeImpl> {
        if ops.flipped {
            Some(CalleeImpl {
                ty: format!("bidir::then::Then::<{}, {}>", ops.ty, self.type_name()),
                flipped: true,
            })
        } else {
            None
        }
    }

    /// The field the two concatenate to.
    fn whole(self) -> Option<types::Int> {
        types::Int::bits(self.high.checked_add(self.low)?).ok()
    }

    /// The type standing for it: `Split19x2`.
    fn type_name(self) -> String {
        format!("Split{}x{}", self.high, self.low)
    }
}

/// A definition the crate itself supplies for a built-in operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Builtin {
    /// The bitwise split mapping for two bit fields: `Split19x2`.
    Split(Split),
}

/// The definition as Rust: `prim::define_split!(pub(crate) Split19x2, b21, b19, b2);`.
impl fmt::Display for Builtin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Split(split) => write!(
                f,
                "prim::define_split!(pub(crate) {}, b{}, b{}, b{});",
                split.type_name(),
                split.high + split.low,
                split.high,
                split.low,
            ),
        }
    }
}

/// The builtins required by `file`.
pub(crate) fn builtins(program: &Program, file: &bi::File) -> Result<BTreeSet<Builtin>, Error> {
    let mut used = BTreeSet::new();
    for clause in file.defined_mappings().flat_map(|m| &m.clauses) {
        for step in derive::sites(program, clause)?.calls() {
            if let types::Callee::Arith(map) = &step.callee {
                used.extend(Split::concatenating(map).map(Builtin::Split));
            }
        }
    }
    Ok(used)
}

/// The module defining each of `builtins`.
pub(crate) fn builtins_module(builtins: &BTreeSet<Builtin>) -> Result<String, fmt::Error> {
    let mut out = String::new();
    writeln!(out, "{GENERATED_HEADER}")?;
    writeln!(out)?;
    writeln!(out, "use prim::*;")?;
    writeln!(out, "use vstd::prelude::*;")?;
    writeln!(out)?;
    writeln!(out, "verus! {{")?;
    writeln!(out)?;
    for builtin in builtins {
        writeln!(out, "{builtin}")?;
    }
    writeln!(out)?;
    writeln!(out, "}} // verus!")?;
    Ok(out)
}

/// Check that `prim` has a mapping for the arithmetic of every clause `file`
/// defines.
fn check_prim_maps(program: &Program, file: &bi::File) -> Result<(), Error> {
    for mapping in file.defined_mappings() {
        for clause in &mapping.clauses {
            for step in derive::sites(program, clause)?.calls() {
                if let types::Callee::Arith(map) = &step.callee
                    && CalleeImpl::arith(map).is_none()
                {
                    fail!(
                        step.binding.pos(),
                        "{}: prim has no mapping for {map}",
                        step.binding
                    );
                }
            }
        }
    }
    Ok(())
}

/// Check that `prim` has a type for every integer `file` declares.
fn check_prim_types(file: &bi::File) -> Result<(), Error> {
    for decl in &file.decls {
        match &decl.x {
            bi::DeclKind::Struct(s) => {
                for field in &s.fields {
                    check_prim_type(&field.name, &field.ty)?;
                }
            }
            bi::DeclKind::Mapping(bi::DeclMapping { sig, .. })
            | bi::DeclKind::ExternMapping(sig) => {
                for side in Side::both() {
                    let param = &sig.ends.on(side).param;
                    check_prim_type(&param.name, &param.ty)?;
                }
            }
            bi::DeclKind::Enum(_) | bi::DeclKind::ExternType(_) => {}
        }
    }
    Ok(())
}

/// Check that `prim` has a type for every integer in `t`, which `name` is
/// declared.
fn check_prim_type(name: &Ident, t: &types::Type) -> Result<(), Error> {
    match t {
        types::Type::Int(int) => {
            if !has_prim_type(int) {
                fail!(name.pos(), "{name}: prim has no type for {int}");
            }
        }
        types::Type::Refined(refined) => {
            if !has_prim_base_type(&refined.base) {
                fail!(name.pos(), "{name}: prim has no type for {refined}");
            }
        }
        types::Type::Named(_) => {}
        types::Type::Tuple(elems) => {
            for elem in elems {
                check_prim_type(name, elem)?;
            }
        }
    }
    Ok(())
}

/// Reports whether `prim` has a type for `int`.
fn has_prim_type(int: &types::Int) -> bool {
    let backing = int.backing();
    match int.kind() {
        types::IntKind::Bits(_) => true,
        types::IntKind::Bounded(_) => !backing.is_signed(),
        types::IntKind::Scaled { .. }
        | types::IntKind::Offset { .. }
        | types::IntKind::Affine { .. } => has_prim_progressions(backing),
        types::IntKind::Signed { stride, last_index } => has_prim_signed(
            backing,
            types::BackingType::for_value(last_index),
            types::BackingType::for_value(stride),
        ),
    }
}

/// Reports whether `prim` has a type for `int` that can be a refined base type.
fn has_prim_base_type(int: &types::Int) -> bool {
    match int.kind() {
        types::IntKind::Bits(_)
        | types::IntKind::Bounded(_)
        | types::IntKind::Scaled { .. }
        | types::IntKind::Offset { .. }
        | types::IntKind::Affine { .. } => has_prim_type(int),
        types::IntKind::Signed { .. } => false,
    }
}

/// Reports whether `prim` has the progressions of `backing`'s values.
fn has_prim_progressions(backing: types::BackingType) -> bool {
    matches!(backing, types::BackingType::U8 | types::BackingType::U16)
}

/// Reports whether `prim` has a signed `backing` stored in `index` and scaled
/// by `scale`.
fn has_prim_signed(
    backing: types::BackingType,
    index: types::BackingType,
    scale: types::BackingType,
) -> bool {
    // Every signed type is scaled by a `u16`.
    if !matches!(scale, types::BackingType::U8 | types::BackingType::U16) {
        return false;
    }
    match backing {
        types::BackingType::I16 => {
            matches!(index, types::BackingType::U8 | types::BackingType::U16)
        }
        types::BackingType::I32 | types::BackingType::I64 => index == types::BackingType::U32,
        types::BackingType::U8
        | types::BackingType::U16
        | types::BackingType::U32
        | types::BackingType::I8 => false,
    }
}

/// A bidsl type as its Rust representation.
///
/// An integer takes the name `prim` gives a type of its shape, whether or not
/// `prim` has that type.
pub fn ty(t: &types::Type) -> String {
    match t {
        types::Type::Int(int) => int_ty(int),
        types::Type::Refined(refined) => refined_ty(refined),
        types::Type::Named(name) => name.to_string(),
        types::Type::Tuple(elems) => {
            let elems: Vec<String> = elems.iter().map(ty).collect();
            format!("({})", elems.join(", "))
        }
    }
}

/// Rust representation of a refined integer type, as `prim` names a type of
/// its shape.
fn int_ty(int: &types::Int) -> String {
    let value = int.backing().to_string().to_uppercase();
    match int.kind() {
        types::IntKind::Bits(width) => format!("b{width}"),
        types::IntKind::Bounded(max) => format!("{value}Max<{max}>"),
        types::IntKind::Scaled { stride, last_index } => format!(
            "Scaled{value}In{}<{stride}, {last_index}>",
            index_ty(last_index),
        ),
        types::IntKind::Offset { min, last_index } => format!(
            "Offset{value}In{}<{min}, {last_index}>",
            index_ty(last_index),
        ),
        types::IntKind::Affine {
            min,
            stride,
            last_index,
        } => format!(
            "Affine{value}In{}<{min}, {stride}, {last_index}>",
            index_ty(last_index),
        ),
        types::IntKind::Signed { stride, last_index } => format!(
            "Signed{value}In{}<{stride}, {last_index}>",
            index_ty(last_index),
        ),
    }
}

/// Rust representation of a refined integer type: `prim`'s `Refined` over
/// its base and predicate.
fn refined_ty(refined: &types::Refined) -> String {
    format!(
        "Refined<{}, {}>",
        int_ty(&refined.base),
        predicate_ty(&refined.predicate, &refined.base),
    )
}

/// `prim`'s predicate on values of `base`: `Not<InRange<3, 3>>` for `!= 3`.
fn predicate_ty(predicate: &types::Predicate, base: &types::Int) -> String {
    match predicate {
        types::Predicate::Compare(comparison, v) => compare_ty(*comparison, *v, base),
        types::Predicate::Not(p) => format!("Not<{}>", predicate_ty(p, base)),
        types::Predicate::And(p, q) => {
            format!("And<{}, {}>", predicate_ty(p, base), predicate_ty(q, base))
        }
        types::Predicate::Or(p, q) => {
            format!("Or<{}, {}>", predicate_ty(p, base), predicate_ty(q, base))
        }
    }
}

/// `prim`'s predicate comparing a value of `base` with `v`: `InRange<0, 3>`
/// for `<= 3`.
fn compare_ty(comparison: types::Comparison, v: i64, base: &types::Int) -> String {
    let values = base.refinement();
    let (lo, hi) = (values.min, values.largest());
    // A strict comparison is the complement of the range it leaves out, so no
    // constant is offset by one.
    match comparison {
        types::Comparison::Equal => format!("InRange<{v}, {v}>"),
        types::Comparison::NotEqual => format!("Not<InRange<{v}, {v}>>"),
        types::Comparison::Less => format!("Not<InRange<{v}, {hi}>>"),
        types::Comparison::LessOrEqual => format!("InRange<{lo}, {v}>"),
        types::Comparison::Greater => format!("Not<InRange<{lo}, {v}>>"),
        types::Comparison::GreaterOrEqual => format!("InRange<{v}, {hi}>"),
    }
}

/// A type as the path its associated functions are called through: `b3`, or
/// `<Refined<b3, Not<InRange<3, 3>>>>` for one with parameters.
fn type_path(t: &types::Type) -> String {
    if let types::Type::Int(int) = t
        && let types::IntKind::Bits(_) = int.kind()
    {
        return ty(t);
    }
    format!("<{}>", ty(t))
}

/// The `prim` name of the integer holding an index up to `last`.
fn index_ty(last: u32) -> String {
    format!("U{}", types::BackingType::for_value(last).bits())
}

/// A parameter list, as a signature carries it.
fn params(params: &[uni::FuncParam]) -> String {
    params
        .iter()
        .map(|p| format!("{}: {}", p.name, ty(&p.ty)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The accessor that reads a `bN`'s raw value.
fn value_read(mode: Mode) -> &'static str {
    match mode {
        Mode::Spec => "@",
        Mode::Exec => ".value()",
    }
}
