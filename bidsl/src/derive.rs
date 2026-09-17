//! Derivations over one clause.

use std::fmt;

use indexmap::IndexMap;
use strum::{Display, VariantArray};

use crate::bi::{
    BitsLit, Call, Clause, DeclMapping, Dir, Ends, Expr, ExprKind, File, Ident, Side, Value,
    ValueField, ValueKind,
};
use crate::diag::Error;

/// One member of a value: a named struct field, or a tuple position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Member {
    Named(Ident),
    Index(usize),
}

/// Where a value sits in one end of a clause.
///
/// The whole end is the empty path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Path(Vec<Member>);

impl Path {
    /// The steps from the whole end down to the value.
    pub fn members(&self) -> &[Member] {
        &self.0
    }
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for member in &self.0 {
            match member {
                Member::Named(name) => write!(f, ".{name}")?,
                Member::Index(index) => write!(f, ".{index}")?,
            }
        }
        Ok(())
    }
}

/// One call in a clause, and its two ends.
///
/// In `Umulh { xd } <-> Enc { rd: encdec_gpr(xd) }` the call on the right end
/// takes `xd` as its argument and fills the field `rd`. Building the right end
/// starts from the argument `xd` and produces `rd`; reading the right end
/// starts from `rd` and produces the argument `xd`.
#[derive(Debug)]
pub struct Step<'a> {
    pub mapping: &'a Ident,
    /// The end of the clause the call is written on.
    pub side: Side,
    /// Where the call's value sits in that end.
    pub at: Path,
    /// What the call's value is called, in the code that runs it.
    ///
    /// The field's name, which is the last member of `at` and not the whole
    /// of it: the call in `B { p: C { q: f(x) } }` binds `q`, at `.p.q`.
    pub binding: &'a Ident,
    /// The call's other end.
    pub arg: &'a Value,
}

/// A bit literal, and where it sits.
#[derive(Debug, Clone)]
pub struct Literal {
    pub at: Path,
    pub lit: BitsLit,
}

/// A defaulted position, and what the clause writes there.
#[derive(Debug, Clone)]
pub struct Defaulted {
    pub at: Path,
    pub value: Expr,
}

/// A property a mapping is claimed to have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Display, VariantArray)]
#[strum(serialize_all = "snake_case")]
pub enum Law {
    RoundTripLeft,
    RoundTripRight,
    LandsRight,
    LandsLeft,
}

impl Law {
    /// The end the law's value is taken from.
    pub fn subject(self) -> Side {
        match self {
            Self::RoundTripLeft | Self::LandsRight => Side::Left,
            Self::RoundTripRight | Self::LandsLeft => Side::Right,
        }
    }

    /// The end the law's body builds.
    pub fn builds(self) -> Side {
        match self {
            Self::RoundTripLeft | Self::LandsRight => Side::Right,
            Self::RoundTripRight | Self::LandsLeft => Side::Left,
        }
    }

    /// Reports whether the law returns to the value it was given.
    pub fn round_trips(self) -> bool {
        match self {
            Self::RoundTripLeft | Self::RoundTripRight => true,
            Self::LandsRight | Self::LandsLeft => false,
        }
    }

    /// The directions the law's statement names.
    ///
    /// A round trip names both, in the order it runs them. A landing law
    /// names only the one that reaches the end it lands on.
    pub fn directions(self) -> &'static [Dir] {
        match self {
            Self::RoundTripLeft => &[Dir::Forward, Dir::Backward],
            Self::RoundTripRight => &[Dir::Backward, Dir::Forward],
            Self::LandsRight => &[Dir::Forward],
            Self::LandsLeft => &[Dir::Backward],
        }
    }
}

/// What a law body proof references.
#[derive(Debug, Clone)]
pub enum Cite {
    /// The callee's same law, run on the value the call takes.
    CalleeLaw(CalleeLaw),
    /// A fact the refinement establishes and nothing else does.
    Refined(RefinedFact),
}

/// A law of a mapping a clause calls.
#[derive(Debug, Clone)]
pub struct CalleeLaw {
    pub mapping: Ident,
    /// Where the value the call takes sits, on each end.
    pub at: Ends<Path>,
}

/// A fact about a refinement type value.
#[derive(Debug, Clone)]
pub enum RefinedFact {
    /// Viewing a refined value built from a literal recovers the literal.
    ViewOfLiteral(Literal),
    /// Building a refined value from its own view recovers the value.
    ValueOfView(Path),
}

/// A condition the values an end prefers satisfy.
#[derive(Debug, Clone)]
pub enum Cond {
    /// The position holds what a clause writes there by default.
    Equals(Defaulted),
}

/// The properties a mapping is claimed to have, and what each one rests on.
#[derive(Debug)]
pub struct Properties {
    mapping: Ident,
    cites: IndexMap<Law, Vec<Cite>>,
    preferred: Ends<Vec<Cond>>,
}

impl Properties {
    /// The mapping the properties are of.
    pub fn mapping(&self) -> &Ident {
        &self.mapping
    }

    /// What `law`'s body proof references.
    pub fn cites(&self, law: Law) -> &[Cite] {
        self.cites.get(&law).map_or(&[], Vec::as_slice)
    }

    /// What the values the `side` end prefers satisfy.
    pub fn preferred(&self, side: Side) -> &[Cond] {
        self.preferred.on(side)
    }
}

/// The properties of each mapping the file defines.
pub fn module_properties(file: &File) -> Result<Vec<Properties>, Error> {
    file.defined_mappings().map(properties).collect()
}

/// The properties `mapping` is claimed to have.
pub fn properties(mapping: &DeclMapping) -> Result<Properties, Error> {
    let walked = MappingSites::of(mapping)?;
    let mut cites = IndexMap::new();
    for law in Law::VARIANTS {
        cites.insert(*law, walked.law_cites(*law)?);
    }
    Ok(Properties {
        mapping: mapping.name.clone(),
        cites,
        preferred: Ends {
            left: walked.preferred(Side::Left),
            right: walked.preferred(Side::Right),
        },
    })
}

/// Where each part of a mapping's clauses sits.
#[derive(Debug)]
struct MappingSites<'a> {
    clauses: Vec<Sites<'a>>,
}

impl<'a> MappingSites<'a> {
    fn of(mapping: &'a DeclMapping) -> Result<Self, Error> {
        Ok(Self {
            clauses: mapping
                .clauses()
                .iter()
                .map(sites)
                .collect::<Result<_, Error>>()?,
        })
    }

    /// What the values the `side` end prefers satisfy.
    fn preferred(&self, side: Side) -> Vec<Cond> {
        self.clauses
            .iter()
            .flat_map(|sites| sites.defaults(side))
            .cloned()
            .map(Cond::Equals)
            .collect()
    }

    /// What one law's body refers to, over every clause it holds for.
    fn law_cites(&self, law: Law) -> Result<Vec<Cite>, Error> {
        let mut cites = Vec::new();
        for sites in &self.clauses {
            for call in sites.calls() {
                cites.push(Cite::CalleeLaw(CalleeLaw {
                    mapping: call.mapping.clone(),
                    at: Ends {
                        left: sites.call_path(call, Side::Left)?,
                        right: sites.call_path(call, Side::Right)?,
                    },
                }));
            }
            // Law depends upon relating any literals to their refined type
            // wrappers.
            for literal in sites.literals(law.builds()) {
                cites.push(Cite::Refined(RefinedFact::ViewOfLiteral(literal.clone())));
            }
        }
        // A law that round-trips must establish the inverse relationship
        // between literals and their refined views.
        if law.round_trips() {
            for at in self.literal_positions(law.subject()) {
                cites.push(Cite::Refined(RefinedFact::ValueOfView(at)));
            }
        }
        Ok(cites)
    }

    /// The distinct positions of the `side` end a clause writes a literal into.
    fn literal_positions(&self, side: Side) -> Vec<Path> {
        let mut positions: Vec<Path> = Vec::new();
        for sites in &self.clauses {
            for literal in sites.literals(side) {
                if !positions.contains(&literal.at) {
                    positions.push(literal.at.clone());
                }
            }
        }
        positions
    }
}

/// Where each part of a clause sits, on both of its ends.
#[derive(Debug)]
pub struct Sites<'a> {
    ends: Ends<EndSites<'a>>,
}

/// Walk both ends of `clause`, recording where each part of it sits.
pub fn sites(clause: &Clause) -> Result<Sites<'_>, Error> {
    Ok(Sites {
        ends: Ends {
            left: EndWalk::new(Side::Left).run(&clause.x.left)?,
            right: EndWalk::new(Side::Right).run(&clause.x.right)?,
        },
    })
}

impl<'a> Sites<'a> {
    /// The calls, in the order `dir` has to run them.
    ///
    /// Calls on the end being read come first, since the end being built
    /// depends on them.
    pub fn steps(&self, dir: Dir) -> impl Iterator<Item = &Step<'a>> {
        self.calls_on([dir.input(), dir.output()])
    }

    /// The calls, left end first.
    pub fn calls(&self) -> impl Iterator<Item = &Step<'a>> {
        self.calls_on(Side::both())
    }

    fn calls_on(&self, sides: [Side; 2]) -> impl Iterator<Item = &Step<'a>> {
        sides
            .into_iter()
            .flat_map(move |side| self.ends.on(side).calls.iter())
    }

    /// The bit literals the `side` end writes.
    pub fn literals(&self, side: Side) -> &[Literal] {
        &self.ends.on(side).literals
    }

    /// The defaulted positions of the `side` end.
    pub fn defaults(&self, side: Side) -> &[Defaulted] {
        &self.ends.on(side).defaults
    }

    /// Where `var` sits in the `side` end.
    pub fn var_path(&self, var: &Ident, side: Side) -> Result<&Path, Error> {
        self.ends.on(side).vars.get(var).ok_or_else(|| {
            Error::new(
                var.pos(),
                format!("{var} is at no position of the {side} end"),
            )
        })
    }

    /// Where the value `call` takes sits in the `side` end.
    pub fn call_path(&self, call: &Step<'_>, side: Side) -> Result<Path, Error> {
        if call.side == side {
            return Ok(call.at.clone());
        }
        let ValueKind::Var(name) = &call.arg.x else {
            return Err(Error::new(
                call.arg.pos,
                "a call's argument must be a name the other end binds",
            ));
        };
        self.var_path(name, side).cloned()
    }
}

/// Where each part of one end sits.
#[derive(Debug, Default)]
struct EndSites<'a> {
    calls: Vec<Step<'a>>,
    vars: IndexMap<Ident, Path>,
    literals: Vec<Literal>,
    defaults: Vec<Defaulted>,
}

/// A walk over one end of a clause, at the position it has reached.
struct EndWalk<'a> {
    side: Side,
    at: Path,
    sites: EndSites<'a>,
}

impl<'a> EndWalk<'a> {
    fn new(side: Side) -> Self {
        Self {
            side,
            at: Path::default(),
            sites: EndSites::default(),
        }
    }

    fn run(mut self, value: &'a Value) -> Result<EndSites<'a>, Error> {
        self.value(value)?;
        Ok(self.sites)
    }

    /// Record what `value` holds, which is a whole end or a tuple element
    /// rather than a struct field.
    fn value(&mut self, value: &'a Value) -> Result<(), Error> {
        match &value.x {
            ValueKind::Var(name) => {
                self.var(name);
                Ok(())
            }
            ValueKind::Struct(s) => s.fields.iter().try_for_each(|f| self.field(f)),
            ValueKind::Tuple(elems) => elems
                .iter()
                .enumerate()
                .try_for_each(|(index, e)| self.within(Member::Index(index), |walk| walk.value(e))),
            ValueKind::Call(_) => Err(Error::new(
                value.pos,
                "a call may only appear as a struct field's value",
            )),
            ValueKind::BitsLit(lit) => {
                self.literal(lit);
                Ok(())
            }
            // A defaulted position fixes what one direction writes there, and
            // a literal there is refined exactly as one written directly is.
            ValueKind::Default(e) => {
                self.sites.defaults.push(Defaulted {
                    at: self.at.clone(),
                    value: e.clone(),
                });
                match &e.x {
                    ExprKind::BitsLit(lit) => self.literal(lit),
                    ExprKind::Var(_) | ExprKind::Variant(_) => {}
                }
                Ok(())
            }
            ValueKind::Variant(_) => Ok(()),
        }
    }

    /// Record what `field` holds. A call written as the field's value takes the
    /// field's name.
    fn field(&mut self, field: &'a ValueField) -> Result<(), Error> {
        self.within(Member::Named(field.name.clone()), |walk| {
            match &field.value {
                // A field named alone carries a variable of that name.
                None => {
                    walk.var(&field.name);
                    Ok(())
                }
                Some(value) => match &value.x {
                    ValueKind::Call(call) => walk.step(call, &field.name),
                    _ => walk.value(value),
                },
            }
        })
    }

    /// Record `call`, at the field it fills.
    ///
    /// The argument is left where it is written rather than descended into: a
    /// name there sits at no position of this end, since the call occupies the
    /// position it fills.
    fn step(&mut self, call: &'a Call, binding: &'a Ident) -> Result<(), Error> {
        reject_calls(&call.arg)?;
        self.sites.calls.push(Step {
            mapping: &call.mapping,
            side: self.side,
            at: self.at.clone(),
            binding,
            arg: &call.arg,
        });
        Ok(())
    }

    /// Record a bit literal at the current position.
    fn literal(&mut self, lit: &BitsLit) {
        self.sites.literals.push(Literal {
            at: self.at.clone(),
            lit: lit.clone(),
        });
    }

    /// Record a variable at the current position, keeping the first of a
    /// repeated name.
    fn var(&mut self, name: &Ident) {
        let at = self.at.clone();
        self.sites.vars.entry(name.clone()).or_insert(at);
    }

    /// Walk `under`, at the position `member` opens.
    fn within(
        &mut self,
        member: Member,
        under: impl FnOnce(&mut Self) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.at.0.push(member);
        let result = under(self);
        self.at.0.pop();
        result
    }
}

/// Reject a call anywhere in `value`.
fn reject_calls(value: &Value) -> Result<(), Error> {
    match &value.x {
        ValueKind::Call(_) => Err(Error::new(
            value.pos,
            "a call may not appear in another call's argument",
        )),
        ValueKind::Struct(s) => s
            .fields
            .iter()
            .try_for_each(|f| f.value.as_ref().map_or(Ok(()), reject_calls)),
        ValueKind::Tuple(elems) => elems.iter().try_for_each(reject_calls),
        ValueKind::Var(_)
        | ValueKind::BitsLit(_)
        | ValueKind::Variant(_)
        | ValueKind::Default(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bi::{DeclKind, DeclMapping};
    use crate::program::Program;

    /// The one mapping declared in `src`.
    fn mapping(src: &str) -> DeclMapping {
        let mut program = Program::new();
        let id = program.add_text("test", src).unwrap();
        match program.module(id).ast.decls[0].x.clone() {
            DeclKind::Mapping(m) => m,
            other => panic!("expected a mapping, got {other:?}"),
        }
    }

    /// The steps of the one clause in `mapping`, one per line.
    fn steps_of(mapping: &DeclMapping, dir: Dir) -> Result<String, Error> {
        Ok(sites(&mapping.clauses()[0])?
            .steps(dir)
            .map(render)
            .collect::<Vec<_>>()
            .join("\n"))
    }

    /// One step as `<mapping> <side><at> <binding> <arg>`.
    fn render(step: &Step<'_>) -> String {
        format!(
            "{} {}{} {} {}",
            step.mapping,
            step.side,
            step.at,
            step.binding,
            show(step.arg),
        )
    }

    /// Where `var` sits in the `side` end of the one clause in `mapping`.
    fn path_of(mapping: &DeclMapping, var: &str, side: Side) -> Result<String, Error> {
        Ok(sites(&mapping.clauses()[0])?
            .var_path(&Ident::synthetic(var), side)?
            .to_string())
    }

    /// A value, in enough detail to tell the cases apart.
    fn show(value: &Value) -> String {
        match &value.x {
            ValueKind::Var(name) => name.to_string(),
            ValueKind::Struct(s) => format!("{} {{ .. }}", s.name),
            ValueKind::Tuple(_) => "( .. )".to_string(),
            other => format!("{other:?}"),
        }
    }

    const WIRING: &str = "mapping m (asm: A) <-> (enc: E) {
        A { xd, xn } <-> E { rn: f(xn), rd: f(xd) },
    }";

    #[test]
    fn test_call_takes_field_name() {
        let m = mapping(WIRING);
        let expected = "f right.rn rn xn\nf right.rd rd xd";

        // Every call is on one end, so both directions run the same list.
        assert_eq!(steps_of(&m, Dir::Forward).unwrap(), expected);
        assert_eq!(steps_of(&m, Dir::Backward).unwrap(), expected);
    }

    #[test]
    fn test_read_end_precedes_built_end() {
        let m = mapping(
            "mapping m (a: A) <-> (b: B) {
                A { p: f(x) } <-> B { q: g(y) },
            }",
        );

        assert_eq!(
            steps_of(&m, Dir::Forward).unwrap(),
            "f left.p p x\ng right.q q y",
        );
        assert_eq!(
            steps_of(&m, Dir::Backward).unwrap(),
            "g right.q q y\nf left.p p x",
        );
    }

    #[test]
    fn test_nested_call_takes_inner_field_name() {
        let m = mapping(
            "mapping m (a: A) <-> (b: B) {
                a <-> B { p: C { q: f(x) } },
            }",
        );

        assert_eq!(steps_of(&m, Dir::Forward).unwrap(), "f right.p.q q x");
    }

    #[test]
    fn test_call_argument_may_be_struct() {
        let m = mapping(
            "mapping m (a: A) <-> (b: B) {
                a <-> B { p: f(C { u, v }) },
            }",
        );

        assert_eq!(steps_of(&m, Dir::Forward).unwrap(), "f right.p p C { .. }");
    }

    #[test]
    fn test_rejects_call_at_tuple_position() {
        let m = mapping(
            "mapping m (a: A) <-> (b: B) {
                a <-> (f(x), y),
            }",
        );

        assert_eq!(
            steps_of(&m, Dir::Forward).unwrap_err().message,
            "a call may only appear as a struct field's value",
        );
    }

    #[test]
    fn test_rejects_call_in_call_argument() {
        let m = mapping(
            "mapping m (a: A) <-> (b: B) {
                a <-> B { p: f(g(x)) },
            }",
        );

        assert_eq!(
            steps_of(&m, Dir::Forward).unwrap_err().message,
            "a call may not appear in another call's argument",
        );
    }

    #[test]
    fn test_rejects_struct_call_argument() {
        let m = mapping(
            "mapping m (a: A) <-> (b: B) {
                a <-> B { p: f(C { u, v }) },
            }",
        );

        assert_eq!(
            properties(&m).unwrap_err().message,
            "a call's argument must be a name the other end binds",
        );
    }

    #[test]
    fn test_field_path() {
        let m = mapping(WIRING);

        assert_eq!(path_of(&m, "xn", Side::Left).unwrap(), ".xn");
    }

    #[test]
    fn test_nested_struct_path() {
        let m = mapping(
            "mapping m (a: A) <-> (b: B) {
                a <-> B { p: C { q: x } },
            }",
        );

        assert_eq!(path_of(&m, "x", Side::Right).unwrap(), ".p.q");
    }

    #[test]
    fn test_tuple_element_path() {
        let m = mapping(
            "mapping m (a: A) <-> (b: B) {
                a <-> (x, y),
            }",
        );

        assert_eq!(path_of(&m, "y", Side::Right).unwrap(), ".1");
    }

    #[test]
    fn test_whole_end_path() {
        let m = mapping(
            "mapping m (a: A) <-> (b: B) {
                a <-> B { p: f(a) },
            }",
        );

        assert_eq!(path_of(&m, "a", Side::Left).unwrap(), "");
    }

    #[test]
    fn test_rejects_unplaced_name() {
        let m = mapping(WIRING);

        // The call at `rn` occupies that position, not its argument.
        assert_eq!(
            path_of(&m, "xn", Side::Right).unwrap_err().message,
            "xn is at no position of the right end",
        );
    }
}
