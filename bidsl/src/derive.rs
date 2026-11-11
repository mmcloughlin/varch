//! Derivations over one clause.

use std::fmt;

use strum::{Display, VariantArray};

use crate::bi::{
    Apply, BitsLit, Clause, DeclKind, DeclMapping, Dir, Ends, Expr, ExprKind, File, Ident, Map,
    MappingParam, Positioned, Side, Signature, Value, ValueField, ValueKind,
};
use crate::diag::{Error, diag, fail};
use crate::program::Program;
use crate::types::{Argument, ArithMap, Callee, Int, Operation, Type, Values};

/// One member of a value: a struct field or a tuple position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Member {
    Named(StructField),
    Index(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructField {
    pub struct_name: Ident,
    pub field: Ident,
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

    /// The position of `member` within this one.
    pub(crate) fn join(&self, member: Member) -> Self {
        let mut members = self.0.clone();
        members.push(member);
        Self(members)
    }

    /// The type of the position, in an end that is a value of `end`.
    pub(crate) fn ty_in<'a>(
        &self,
        program: &'a Program,
        end: &'a MappingParam,
    ) -> Result<&'a Type, Error> {
        let mut ty = &end.ty;
        for member in &self.0 {
            let within = match (member, ty) {
                (Member::Named(field), _) => program.field_ty(&field.struct_name, &field.field),
                (Member::Index(index), Type::Tuple(elems)) => elems.get(*index),
                (Member::Index(_), Type::Int(_) | Type::Refined(_) | Type::Named(_)) => None,
            };
            let Some(within) = within else {
                fail!(
                    end.name.pos(),
                    "nothing declares the type of {}{self}",
                    end.name
                );
            };
            ty = within;
        }
        Ok(ty)
    }

    /// The struct field this position fills.
    fn field(&self) -> Option<&StructField> {
        match self.0.last()? {
            Member::Named(field) => Some(field),
            Member::Index(_) => None,
        }
    }
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for member in &self.0 {
            match member {
                Member::Named(field) => write!(f, ".{}", field.field)?,
                Member::Index(index) => write!(f, ".{index}")?,
            }
        }
        Ok(())
    }
}

/// One call in a clause, and its two ends.
///
/// In `Umulh { xd } <-> Enc { rd: encdec_gpr(xd) }` the call on the right end
/// takes `xd` as its argument and fills the field `rd`.
#[derive(Debug)]
pub struct Step<'a> {
    pub callee: Callee,
    /// The end of the clause the call is written on.
    pub side: Side,
    /// Where the call's value sits in that end.
    pub at: Path,
    /// What the call's value is called in the code that runs it.
    ///
    /// The call in `B { p: C { q: f(x) } }` binds `q`, at `.p.q`.
    pub binding: &'a Ident,
    /// The call's other end.
    pub arg: &'a Value,
}

impl Step<'_> {
    /// The direction the callee runs when the clause runs `dir`.
    ///
    /// A call runs in the mode of the end it is written on.
    pub fn callee_dir(&self, dir: Dir) -> Dir {
        self.side.mode(dir).dir()
    }

    /// The callee's end that the clause's `side` end holds.
    pub fn callee_side(&self, side: Side) -> Side {
        self.callee_dir(Dir::reading(side)).input()
    }

    /// The callee's law that `law` of the enclosing mapping depends on.
    pub fn callee_law(&self, law: Law) -> Law {
        law.about(self.callee_side(law.subject()))
    }

    /// How the clause writes the call's value on the `side` end.
    ///
    /// On the end the call is written on, it is the name of the field the
    /// call fills. On the other end, it is the call's argument.
    pub fn value_on(&self, side: Side) -> Value {
        if side == self.side {
            Positioned::new(self.binding.pos(), ValueKind::Var(self.binding.clone()))
        } else {
            self.arg.clone()
        }
    }
}

#[derive(Debug, Clone)]
pub struct Literal {
    pub at: Path,
    pub lit: BitsLit,
}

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
    TotalForward,
    TotalBackward,
}

impl Law {
    /// The end the law's value is taken from.
    pub fn subject(self) -> Side {
        match self {
            Self::RoundTripLeft | Self::LandsRight | Self::TotalForward => Side::Left,
            Self::RoundTripRight | Self::LandsLeft | Self::TotalBackward => Side::Right,
        }
    }

    /// The same law about the other end.
    #[must_use]
    pub fn mirror(self) -> Self {
        match self {
            Self::RoundTripLeft => Self::RoundTripRight,
            Self::RoundTripRight => Self::RoundTripLeft,
            Self::LandsRight => Self::LandsLeft,
            Self::LandsLeft => Self::LandsRight,
            Self::TotalForward => Self::TotalBackward,
            Self::TotalBackward => Self::TotalForward,
        }
    }

    /// The same law about the `side` end.
    #[must_use]
    pub fn about(self, side: Side) -> Self {
        if self.subject() == side {
            self
        } else {
            self.mirror()
        }
    }

    /// The end the law's body builds.
    pub fn builds(self) -> Side {
        match self {
            Self::RoundTripLeft | Self::LandsRight | Self::TotalForward => Side::Right,
            Self::RoundTripRight | Self::LandsLeft | Self::TotalBackward => Side::Left,
        }
    }

    /// Reports whether the law returns to the value it was given.
    pub fn round_trips(self) -> bool {
        match self {
            Self::RoundTripLeft | Self::RoundTripRight => true,
            Self::LandsRight | Self::LandsLeft | Self::TotalForward | Self::TotalBackward => false,
        }
    }

    /// Reports whether the law says a direction is total.
    pub fn is_totality(self) -> bool {
        match self {
            Self::TotalForward | Self::TotalBackward => true,
            Self::RoundTripLeft | Self::RoundTripRight | Self::LandsRight | Self::LandsLeft => {
                false
            }
        }
    }

    /// The directions the law's statement names.
    ///
    /// A round trip names both, in the order it runs them.
    pub fn directions(self) -> &'static [Dir] {
        match self {
            Self::RoundTripLeft => &[Dir::Forward, Dir::Backward],
            Self::RoundTripRight => &[Dir::Backward, Dir::Forward],
            Self::LandsRight | Self::TotalForward => &[Dir::Forward],
            Self::LandsLeft | Self::TotalBackward => &[Dir::Backward],
        }
    }
}

/// The body of one law's proof.
#[derive(Debug, Clone)]
pub struct LawBody {
    /// The law the body proves.
    pub law: Law,
    /// Facts about refined values that hold for every clause.
    pub facts: Vec<RefinedFact>,
    /// Each clause's callee citations, in clause order.
    ///
    /// Empty where no clause calls anything.
    pub arms: Vec<Arm<CalleeLaw>>,
}

/// One clause's arm in a match over one end of a mapping.
#[derive(Debug, Clone)]
pub struct Arm<T> {
    /// The clause's end, which binds the names the items take.
    pub pattern: Value,
    /// What the clause contributes at that end.
    pub items: Vec<T>,
}

/// A law of a mapping a clause calls.
#[derive(Debug, Clone)]
pub struct CalleeLaw {
    pub callee: Callee,
    /// Which of the callee's own laws this is.
    pub law: Law,
    /// What the clause writes on the subject end for the law's value.
    pub value: Value,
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
    /// The callee prefers the value the clause writes there.
    Callee(CalleePreferred),
}

/// The preferred set of a mapping a clause calls, on one of its ends.
#[derive(Debug, Clone)]
pub struct CalleePreferred {
    pub callee: Callee,
    /// Which of the callee's own ends this is.
    pub side: Side,
    /// What the clause writes for the value on the caller's end.
    pub value: Value,
}

/// The properties a mapping is claimed to have.
#[derive(Debug)]
pub struct Properties {
    mapping: Ident,
    bodies: Vec<LawBody>,
    preferred: Ends<Vec<Arm<Cond>>>,
}

impl Properties {
    /// The mapping the properties are of.
    pub fn mapping(&self) -> &Ident {
        &self.mapping
    }

    /// The body of each law's proof.
    ///
    /// A totality law is present only if the signature declares it.
    pub fn bodies(&self) -> &[LawBody] {
        &self.bodies
    }

    /// What the values the `side` end prefers satisfy, clause by clause.
    ///
    /// Empty where no clause fixes anything at that end.
    pub fn preferred(&self, side: Side) -> &[Arm<Cond>] {
        self.preferred.on(side)
    }
}

/// The properties of each mapping the file defines.
pub fn module_properties(program: &Program, file: &File) -> Result<Vec<Properties>, Error> {
    file.defined_mappings()
        .map(|mapping| properties(program, mapping))
        .collect()
}

/// The mappings defined outside bidsl that `file`'s clauses call.
pub fn extern_callees<'a>(
    program: &'a Program,
    file: &'a File,
) -> Result<Vec<&'a Signature>, Error> {
    let mut callees = Vec::new();
    for clause in file.defined_mappings().flat_map(|m| &m.clauses) {
        for step in sites(program, clause)?.calls() {
            if let Callee::Mapping(name) = &step.callee
                && let Some(DeclKind::ExternMapping(sig)) = program.decl(name.as_str())
                && !callees.contains(&sig)
            {
                callees.push(sig);
            }
        }
    }
    Ok(callees)
}

/// The properties `mapping` is claimed to have.
pub fn properties(program: &Program, mapping: &DeclMapping) -> Result<Properties, Error> {
    Ok(clause_sites(program, mapping)?.laws(&mapping.sig))
}

/// Where each part of every clause of `mapping` sits.
fn clause_sites<'a>(
    program: &'a Program,
    mapping: &'a DeclMapping,
) -> Result<MappingSites<'a>, Error> {
    Ok(MappingSites {
        clauses: mapping
            .clauses
            .iter()
            .map(|clause| sites(program, clause))
            .collect::<Result<_, Error>>()?,
    })
}

/// Where each part of a mapping's clauses sits.
#[derive(Debug)]
struct MappingSites<'a> {
    clauses: Vec<Sites<'a>>,
}

impl MappingSites<'_> {
    /// The properties the clauses establish for the mapping `sig` declares.
    fn laws(self, sig: &Signature) -> Properties {
        let mut bodies = Vec::new();
        for law in Law::VARIANTS {
            // Skip a totality law the mapping does not declare.
            if law.is_totality() && !sig.ends.on(law.subject()).total {
                continue;
            }
            bodies.push(self.law_body(*law));
        }
        Properties {
            mapping: sig.name.clone(),
            bodies,
            preferred: Ends {
                left: self.preferred(Side::Left),
                right: self.preferred(Side::Right),
            },
        }
    }

    /// What the values the `side` end prefers satisfy, clause by clause.
    fn preferred(&self, side: Side) -> Vec<Arm<Cond>> {
        let mut arms = Vec::new();
        for sites in &self.clauses {
            // The clause's defaults, then what each callee prefers of the value
            // the clause writes for it.
            let defaults = sites.defaults(side).map(Cond::Equals);
            let callees = sites.calls().map(|call| {
                Cond::Callee(CalleePreferred {
                    callee: call.callee.clone(),
                    side: call.callee_side(side),
                    value: call.value_on(side),
                })
            });
            arms.push(Arm {
                pattern: sites.clause.x.on(side).clone(),
                items: defaults.chain(callees).collect(),
            });
        }

        // Drop the arms where no clause fixes anything.
        if arms.iter().all(|arm| arm.items.is_empty()) {
            arms.clear();
        }
        arms
    }

    /// The body of `law`'s proof.
    fn law_body(&self, law: Law) -> LawBody {
        let mut facts = Vec::new();
        let mut arms = Vec::new();
        for sites in &self.clauses {
            // Law depends upon relating any literals to their refined type
            // wrappers.
            //
            // Skip this for a totality law. It says only that a value is built.
            if !law.is_totality() {
                facts.extend(sites.literals(law.builds()).map(RefinedFact::ViewOfLiteral));
            }

            // Cite the clause's callees in an arm matching its end.
            arms.push(Arm {
                pattern: sites.clause.x.on(law.subject()).clone(),
                items: sites
                    .calls()
                    .map(|call| CalleeLaw {
                        callee: call.callee.clone(),
                        law: call.callee_law(law),
                        value: call.value_on(law.subject()),
                    })
                    .collect(),
            });
        }

        // Drop the arms where no clause calls anything.
        if arms.iter().all(|arm| arm.items.is_empty()) {
            arms.clear();
        }

        // A law that round-trips must establish the inverse relationship
        // between literals and their refined views.
        if law.round_trips() {
            facts.extend(
                self.literal_positions(law.subject())
                    .into_iter()
                    .map(RefinedFact::ValueOfView),
            );
        }
        LawBody { law, facts, arms }
    }

    /// The distinct positions of the `side` end a clause writes a literal into.
    fn literal_positions(&self, side: Side) -> Vec<Path> {
        let mut positions: Vec<Path> = Vec::new();
        for sites in &self.clauses {
            for literal in sites.literals(side) {
                if !positions.contains(&literal.at) {
                    positions.push(literal.at);
                }
            }
        }
        positions
    }
}

/// Where each part of a clause sits on both of its ends.
#[derive(Debug)]
pub struct Sites<'a> {
    clause: &'a Clause,
    ends: Ends<EndSites<'a>>,
}

/// Walk both ends of `clause`.
pub fn sites<'a>(program: &'a Program, clause: &'a Clause) -> Result<Sites<'a>, Error> {
    Ok(Sites {
        clause,
        ends: resolve(
            program,
            Ends {
                left: scan(&clause.x.left)?,
                right: scan(&clause.x.right)?,
            },
        )?,
    })
}

impl<'a> Sites<'a> {
    /// The calls in the order `dir` has to run them.
    ///
    /// Calls on the end being read come first.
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
            .flat_map(move |side| self.ends.on(side).steps.iter())
    }

    /// The bit literals the `side` end writes.
    pub fn literals(&self, side: Side) -> impl Iterator<Item = Literal> {
        self.ends.on(side).sites.iter().filter_map(Site::to_literal)
    }

    /// The defaulted positions of the `side` end.
    pub fn defaults(&self, side: Side) -> impl Iterator<Item = Defaulted> {
        self.ends
            .on(side)
            .sites
            .iter()
            .filter_map(Site::to_defaulted)
    }
}

/// One part of one end of a clause.
#[derive(Debug)]
struct Site<'a> {
    at: Path,
    x: SiteKind<'a>,
}

impl Site<'_> {
    /// This site as the literal written there.
    fn to_literal(&self) -> Option<Literal> {
        match &self.x {
            SiteKind::Literal(lit) => Some(Literal {
                at: self.at.clone(),
                lit: lit.clone(),
            }),
            _ => None,
        }
    }

    /// This site as the position defaulted there.
    fn to_defaulted(&self) -> Option<Defaulted> {
        match &self.x {
            SiteKind::Default(value) => Some(Defaulted {
                at: self.at.clone(),
                value: value.clone(),
            }),
            _ => None,
        }
    }
}

/// What a clause writes at a position.
#[derive(Debug)]
enum SiteKind<'a> {
    /// A name bound there: `rn`.
    Var(&'a Ident),
    /// A bit literal: `0b11111`.
    Literal(BitsLit),
    /// A position one direction fills and the other ignores: `default(0b0)`.
    ///
    /// A bit literal default sits here and as a literal both.
    Default(Expr),
    /// An enum variant: `ShiftType::Lsl`.
    Variant,
    /// A mapping run there.
    Apply(Application<'a>),
}

/// The maps a clause applies at a position, which run as one mapping.
#[derive(Debug)]
struct Application<'a> {
    /// What the mapping's value is called: the field it fills.
    binding: &'a Ident,
    arg: &'a Value,
    /// Each map applied, innermost first, with the value it applies to.
    applies: Vec<&'a Apply>,
}

impl<'a> Application<'a> {
    /// The mapping it runs, where it applies one declared mapping alone.
    fn declared(&self) -> Option<&'a Ident> {
        match self.applies[..] {
            [apply] => match &apply.map {
                Map::Declared(name) => Some(name),
                Map::Operation(_) => None,
            },
            _ => None,
        }
    }

    /// The operations it applies, where it applies operations alone.
    fn operations(&self) -> Result<Vec<Operation>, Error> {
        let mut ops = Vec::new();
        for apply in &self.applies {
            match &apply.map {
                Map::Operation(op) => ops.push(*op),
                Map::Declared(name) => fail!(
                    name.pos(),
                    "composing {name} with other maps is unsupported"
                ),
            }
        }
        Ok(ops)
    }
}

/// Where each part of one end sits, and the mappings it runs.
#[derive(Debug)]
struct EndSites<'a> {
    sites: Vec<Site<'a>>,
    steps: Vec<Step<'a>>,
}

/// What the end `value` holds.
fn scan(value: &Value) -> Result<Vec<Site<'_>>, Error> {
    let mut walk = EndWalk {
        at: Path::default(),
        sites: Vec::new(),
    };
    walk.value(value)?;
    Ok(walk.sites)
}

/// A walk over one end of a clause.
struct EndWalk<'a> {
    at: Path,
    sites: Vec<Site<'a>>,
}

impl<'a> EndWalk<'a> {
    /// Record what `value` holds.
    fn value(&mut self, value: &'a Value) -> Result<(), Error> {
        match &value.x {
            ValueKind::Var(name) => {
                self.site(SiteKind::Var(name));
                Ok(())
            }
            ValueKind::Struct(s) => s.fields.iter().try_for_each(|f| self.field(&s.name, f)),
            ValueKind::Tuple(elems) => elems
                .iter()
                .enumerate()
                .try_for_each(|(index, e)| self.within(Member::Index(index), |walk| walk.value(e))),
            ValueKind::Apply(_) => Err(diag!(
                value.pos,
                "a call or arithmetic anywhere but a struct field's value is unsupported"
            )),
            ValueKind::BitsLit(lit) => {
                self.site(SiteKind::Literal(lit.clone()));
                Ok(())
            }
            ValueKind::Default(e) => {
                self.site(SiteKind::Default(e.clone()));
                match &e.x {
                    ExprKind::BitsLit(lit) => self.site(SiteKind::Literal(lit.clone())),
                    ExprKind::Var(_) | ExprKind::Variant(_) => {}
                }
                Ok(())
            }
            ValueKind::Variant(_) => {
                self.site(SiteKind::Variant);
                Ok(())
            }
        }
    }

    /// Record what the field `field` of a `name` holds.
    ///
    /// Everything below sits at a path this field declares the type of.
    fn field(&mut self, name: &'a Ident, field: &'a ValueField) -> Result<(), Error> {
        let member = Member::Named(StructField {
            struct_name: name.clone(),
            field: field.name.clone(),
        });
        self.within(member, |walk| match &field.value {
            // A field named alone carries a variable of that name.
            None => {
                walk.site(SiteKind::Var(&field.name));
                Ok(())
            }
            Some(value) => match &value.x {
                ValueKind::Apply(apply) => walk.step(apply, &field.name),
                _ => walk.value(value),
            },
        })
    }

    /// Record the maps applied at the field they fill.
    ///
    /// The argument is not descended into, so a name there sits at no
    /// position of this end.
    fn step(&mut self, apply: &'a Apply, binding: &'a Ident) -> Result<(), Error> {
        // The maps applied in turn, innermost first, and the value they apply
        // to.
        let mut applies = vec![apply];
        let mut arg: &'a Value = &apply.arg;
        while let ValueKind::Apply(inner) = &arg.x {
            applies.push(inner);
            arg = &inner.arg;
        }
        applies.reverse();

        self.site(SiteKind::Apply(Application {
            binding,
            arg,
            applies,
        }));
        Ok(())
    }

    /// Record a part of the end at the current position.
    fn site(&mut self, x: SiteKind<'a>) {
        self.sites.push(Site {
            at: self.at.clone(),
            x,
        });
    }

    /// Walk `under` at the position `member` opens.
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

/// Check that a call's argument is built from names `other` binds.
///
/// The direction reading the call's end binds the argument with a pattern
/// that always matches: a name, or a tuple or struct of names.
fn check_arg(arg: &Value, other: &[Site<'_>]) -> Result<(), Error> {
    match &arg.x {
        ValueKind::Var(name) => {
            if bound_at(other, name).is_none() {
                fail!(name.pos(), "{name} is at no position of the other end");
            }
            Ok(())
        }
        ValueKind::Tuple(elems) => elems.iter().try_for_each(|e| check_arg(e, other)),
        ValueKind::Struct(s) => s
            .fields
            .iter()
            .try_for_each(|f| check_arg(&f.to_value(), other)),
        ValueKind::Apply(_) => Err(diag!(
            arg.pos,
            "a call or arithmetic in another step's argument is unsupported"
        )),
        ValueKind::BitsLit(_) | ValueKind::Variant(_) | ValueKind::Default(_) => Err(diag!(
            arg.pos,
            "a call's argument is built from names alone"
        )),
    }
}

/// Where each part of the scanned clause sits.
fn resolve<'a>(program: &Program, scans: Ends<Vec<Site<'a>>>) -> Result<Ends<EndSites<'a>>, Error> {
    let left = steps_of(program, &scans.left, &scans.right, Side::Left)?;
    let right = steps_of(program, &scans.right, &scans.left, Side::Right)?;
    Ok(Ends {
        left: end_sites(scans.left, left),
        right: end_sites(scans.right, right),
    })
}

/// The end's sites, and the steps it runs.
fn end_sites<'a>(sites: Vec<Site<'a>>, steps: Vec<Step<'a>>) -> EndSites<'a> {
    EndSites {
        sites: sites
            .into_iter()
            .filter(|site| !matches!(site.x, SiteKind::Apply(_)))
            .collect(),
        steps,
    }
}

/// Where `name` is first bound among `sites`.
fn bound_at<'a>(sites: &'a [Site<'_>], name: &Ident) -> Option<&'a Path> {
    sites
        .iter()
        .find(|site| matches!(site.x, SiteKind::Var(bound) if bound == name))
        .map(|site| &site.at)
}

/// The steps the applications of `end` stand for.
///
/// Each is typed against `other`, which binds its argument.
fn steps_of<'a>(
    program: &Program,
    end: &[Site<'a>],
    other: &[Site<'a>],
    side: Side,
) -> Result<Vec<Step<'a>>, Error> {
    end.iter()
        .filter_map(|site| match &site.x {
            SiteKind::Apply(a) => Some((&site.at, a)),
            _ => None,
        })
        .map(|(at, a)| {
            let callee = if let Some(name) = a.declared() {
                Callee::Mapping(name.clone())
            } else {
                arith_callee(program, at, a, other)?
            };
            check_arg(a.arg, other)?;
            Ok(Step {
                callee,
                side,
                at: at.clone(),
                binding: a.binding,
                arg: a.arg,
            })
        })
        .collect()
}

/// The integer the field `decl` declares.
fn declared_int(program: &Program, decl: &StructField, name: &Ident) -> Result<Int, Error> {
    match program.field_ty(&decl.struct_name, &decl.field) {
        Some(Type::Int(int)) => Ok(*int),
        Some(Type::Refined(refined)) => Err(diag!(
            name.pos(),
            "{name} is declared {refined}, and arithmetic over a refined integer is not supported"
        )),
        Some(ty) => Err(diag!(
            name.pos(),
            "{name} is declared {ty}, but arithmetic applies to integers"
        )),
        None => Err(diag!(
            name.pos(),
            "nothing declares the type of {name}, so the arithmetic cannot be checked"
        )),
    }
}

/// The integer the other end declares where it binds `name`.
fn bound_int(program: &Program, name: &Ident, other: &[Site<'_>]) -> Result<Int, Error> {
    let Some(at_other) = bound_at(other, name) else {
        fail!(name.pos(), "{name} is at no position of the other end");
    };
    let Some(bound) = at_other.field() else {
        fail!(
            name.pos(),
            "{name} is bound at no struct field, so nothing declares its type"
        );
    };
    declared_int(program, bound, name)
}

/// What the other end declares where it binds `arg`, a name or a tuple of
/// names.
fn bound_argument(program: &Program, arg: &Value, other: &[Site<'_>]) -> Result<Argument, Error> {
    match &arg.x {
        ValueKind::Var(name) => Ok(Argument::Int(bound_int(program, name, other)?)),
        ValueKind::Tuple(elems) => {
            let mut ints = Vec::new();
            for elem in elems {
                let ValueKind::Var(name) = &elem.x else {
                    fail!(elem.pos, "arithmetic applies to a name or a tuple of names");
                };
                ints.push(bound_int(program, name, other)?);
            }
            Ok(Argument::Tuple(ints))
        }
        ValueKind::BitsLit(_)
        | ValueKind::Variant(_)
        | ValueKind::Struct(_)
        | ValueKind::Default(_)
        | ValueKind::Apply(_) => Err(diag!(
            arg.pos,
            "arithmetic applies to a name or a tuple of names"
        )),
    }
}

/// The map the arithmetic at `at` stands for.
fn arith_callee(
    program: &Program,
    at: &Path,
    a: &Application<'_>,
    other: &[Site<'_>],
) -> Result<Callee, Error> {
    let ops = a.operations()?;
    let binding = a.binding;

    // What the two ends declare, at the argument and at the position.
    let argument = bound_argument(program, a.arg, other)?;
    let Some(filled) = at.field() else {
        fail!(
            binding.pos(),
            "{binding} is at no struct field, so nothing declares its type"
        );
    };
    let position = declared_int(program, filled, binding)?;
    let pos = binding.pos();

    // What the operations do to the argument's values.
    let got = ops
        .iter()
        .zip(&a.applies)
        .try_fold(argument.values(), |values, (op, apply)| {
            values
                .apply(*op)
                .map_err(|e| diag!(pos, "{}: {e}", apply.arg.x))
        })?;
    let Values::Int(got) = got else {
        fail!(
            pos,
            "the expression gives a tuple but {binding} is declared {position}"
        );
    };
    if got != position.refinement() {
        fail!(
            pos,
            "the expression gives {got}, and {binding} is declared {position}"
        );
    }

    Ok(Callee::Arith(ArithMap {
        argument,
        ops,
        result: position,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bi::{DeclKind, DeclMapping, FileId};
    use crate::program::Program;

    /// The one mapping declared in `src`.
    fn mapping(src: &str) -> DeclMapping {
        let mut program = Program::new();
        let id = program.add_text("test", src).unwrap();
        match program.module(id).decls[0].x.clone() {
            DeclKind::Mapping(m) => m,
            other => panic!("expected a mapping, got {other:?}"),
        }
    }

    /// The program `src` declares.
    fn program_of(src: &str) -> Program {
        let mut program = Program::new();
        program.add_text("test", src).unwrap();
        program
    }

    /// The first mapping the program defines.
    fn defined(program: &Program) -> &DeclMapping {
        program
            .module(FileId::new(0))
            .defined_mappings()
            .next()
            .unwrap()
    }

    /// The steps of the one clause in `mapping`, one per line.
    fn steps_of(mapping: &DeclMapping, dir: Dir) -> Result<String, Error> {
        steps_with(&Program::new(), mapping, dir)
    }

    /// The steps of the one clause in `mapping`, typed against `program`.
    fn steps_with(program: &Program, mapping: &DeclMapping, dir: Dir) -> Result<String, Error> {
        Ok(sites(program, &mapping.clauses[0])?
            .steps(dir)
            .map(render)
            .collect::<Vec<_>>()
            .join("\n"))
    }

    /// Why `src` is refused.
    fn refusal(src: &str) -> String {
        let program = program_of(src);
        properties(&program, defined(&program))
            .expect_err("the mapping should be refused")
            .message
    }

    /// One step as `<callee> <side><at> <binding> <arg>`.
    fn render(step: &Step<'_>) -> String {
        format!(
            "{} {}{} {} {}",
            step.callee,
            step.side,
            step.at,
            step.binding,
            show(step.arg),
        )
    }

    /// Where `var` sits in the `side` end of the one clause in `mapping`.
    fn path_of(mapping: &DeclMapping, var: &str, side: Side) -> Option<String> {
        let program = Program::new();
        let sites = sites(&program, &mapping.clauses[0]).unwrap();
        bound_at(&sites.ends.on(side).sites, &Ident::synthetic(var)).map(ToString::to_string)
    }

    /// The arms of `law`'s body in `mapping`.
    ///
    /// Each is its pattern, then a line per callee it cites.
    fn arms_of(mapping: &DeclMapping, law: Law) -> String {
        let properties = properties(&Program::new(), mapping).unwrap();
        let body = properties
            .bodies()
            .iter()
            .find(|body| body.law == law)
            .unwrap();
        let mut lines = Vec::new();
        for arm in &body.arms {
            lines.push(arm.pattern.x.to_string());
            for cite in &arm.items {
                lines.push(format!("  {} {} {}", cite.callee, cite.law, cite.value.x));
            }
        }
        lines.join("\n")
    }

    /// The arms of what the `side` end of `mapping` prefers.
    ///
    /// Each is its pattern, then a line per condition it holds.
    fn preferred_of(mapping: &DeclMapping, side: Side) -> String {
        let properties = properties(&Program::new(), mapping).unwrap();
        let mut lines = Vec::new();
        for arm in properties.preferred(side) {
            lines.push(arm.pattern.x.to_string());
            for cond in &arm.items {
                lines.push(match cond {
                    Cond::Equals(defaulted) => {
                        format!("  {side}{} == {}", defaulted.at, defaulted.value.x)
                    }
                    Cond::Callee(callee) => format!(
                        "  {} preferred_{} {}",
                        callee.callee, callee.side, callee.value.x
                    ),
                });
            }
        }
        lines.join("\n")
    }

    /// A value, in enough detail to tell the cases apart.
    fn show(value: &Value) -> String {
        match &value.x {
            ValueKind::Var(name) => name.to_string(),
            ValueKind::Struct(s) => format!("{} {{ .. }}", s.name),
            ValueKind::Tuple(_) => value.x.to_string(),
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
                A { p: f(x), y } <-> B { q: g(y), x },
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
                A { x } <-> B { p: C { q: f(x) } },
            }",
        );

        assert_eq!(steps_of(&m, Dir::Forward).unwrap(), "f right.p.q q x");
    }

    #[test]
    fn test_call_argument_may_be_struct() {
        let m = mapping(
            "mapping m (a: A) <-> (b: B) {
                A { u, v } <-> B { p: f(C { u, v }) },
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
            "a call or arithmetic anywhere but a struct field's value is unsupported",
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
            "composing g with other maps is unsupported",
        );
    }

    #[test]
    fn test_rejects_arith_in_call_argument() {
        let m = mapping(
            "mapping m (a: A) <-> (b: B) {
                a <-> B { p: f(x / 8) },
            }",
        );

        assert_eq!(
            steps_of(&m, Dir::Forward).unwrap_err().message,
            "composing f with other maps is unsupported",
        );
    }

    #[test]
    fn test_rejects_argument_value() {
        for value in ["(0b1, a)", "S::Lsl", "default(0b0)"] {
            let m = mapping(&format!(
                "mapping m (a: A) <-> (b: B) {{
                    a <-> B {{ p: f({value}) }},
                }}"
            ));

            assert_eq!(
                steps_of(&m, Dir::Forward).unwrap_err().message,
                "a call's argument is built from names alone",
            );
        }
    }

    #[test]
    fn test_rejects_unbound_argument_name() {
        let m = mapping(
            "mapping m (a: A) <-> (b: B) {
                A { p: f((x, y)) } <-> B { x },
            }",
        );

        assert_eq!(
            steps_of(&m, Dir::Forward).unwrap_err().message,
            "y is at no position of the other end",
        );
    }

    #[test]
    fn test_cites_at_names() {
        let m = mapping(WIRING);

        // The left end names each call's value by the call's argument, and the
        // right end by the field the call fills.
        assert_eq!(
            arms_of(&m, Law::RoundTripLeft),
            "A { xd, xn }\n  f round_trip_left xn\n  f round_trip_left xd",
        );
        assert_eq!(
            arms_of(&m, Law::RoundTripRight),
            "E { rn: f(xn), rd: f(xd) }\n  f round_trip_right rn\n  f round_trip_right rd",
        );
    }

    #[test]
    fn test_cites_compound_argument() {
        let tuple = mapping(
            "mapping m (a: A) <-> (b: B) {
                A { p: f((x, y)) } <-> B { x, q: Q { y } },
            }",
        );
        let structured = mapping(
            "mapping m (a: A) <-> (b: B) {
                A { u, w } <-> B { p: f(C { u, v: w }) },
            }",
        );

        assert_eq!(
            arms_of(&tuple, Law::RoundTripRight),
            "B { x, q: Q { y } }\n  f round_trip_left (x, y)",
        );
        assert_eq!(
            arms_of(&structured, Law::RoundTripLeft),
            "A { u, w }\n  f round_trip_left C { u, v: w }",
        );
    }

    #[test]
    fn test_prefers_callees() {
        let m = mapping(WIRING);

        // The argument's end takes each callee's left end, and the call's end
        // its right.
        assert_eq!(
            preferred_of(&m, Side::Left),
            "A { xd, xn }\n  f preferred_left xn\n  f preferred_left xd",
        );
        assert_eq!(
            preferred_of(&m, Side::Right),
            "E { rn: f(xn), rd: f(xd) }\n  f preferred_right rn\n  f preferred_right rd",
        );
    }

    #[test]
    fn test_prefers_compound_argument() {
        let m = mapping(
            "mapping m (a: A) <-> (b: B) {
                A { p: f((x, y)) } <-> B { x, q: Q { y } },
            }",
        );

        assert_eq!(
            preferred_of(&m, Side::Left),
            "A { p: f((x, y)) }\n  f preferred_right p",
        );
        assert_eq!(
            preferred_of(&m, Side::Right),
            "B { x, q: Q { y } }\n  f preferred_left (x, y)",
        );
    }

    #[test]
    fn test_prefers_default_in_arm() {
        let m = mapping(
            "mapping m (a: A) <-> (e: E) {
                A { x } <-> E { pad: default(0b1), u: f(x) },
            }",
        );

        assert_eq!(
            preferred_of(&m, Side::Right),
            "E { pad: default(0b1), u: f(x) }\n  right.pad == 0b1\n  f preferred_right u",
        );
    }

    #[test]
    fn test_prefers_by_clause() {
        let m = mapping(
            "mapping m (a: A) <-> (e: E) {
                A { k: K::P, x } <-> E { k: K::P, pad: default(0b0), u: x },
                A { k: K::S, x } <-> E { k: K::S, pad: default(0b1), u: x },
            }",
        );

        assert_eq!(
            preferred_of(&m, Side::Right),
            "E { k: K::P, pad: default(0b0), u: x }\n  right.pad == 0b0\n\
             E { k: K::S, pad: default(0b1), u: x }\n  right.pad == 0b1",
        );
    }

    #[test]
    fn test_no_preference_without_conditions() {
        let m = mapping(
            "mapping m (e: E) <-> (b: bits(1)) {
                E::A <-> 0b0,
                E::B <-> 0b1,
            }",
        );

        assert_eq!(preferred_of(&m, Side::Left), "");
        assert_eq!(preferred_of(&m, Side::Right), "");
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
    fn test_unplaced_name() {
        let m = mapping(WIRING);

        // The call at `rn` occupies that position, not its argument.
        assert_eq!(path_of(&m, "xn", Side::Right), None);
    }

    /// A source declaring the operand, the field, and the mapping between
    /// them, with `expr` written at the field and `field` its declared type.
    fn source(expr: &str, field: &str) -> String {
        format!(
            "struct Asm {{ pimm: u16(0..32760 by 8) }}
             struct Enc {{ imm12: {field} }}
             mapping m (a: Asm) <-> (e: Enc) {{
                 Asm {{ pimm }} <-> Enc {{ imm12: {expr} }},
             }}"
        )
    }

    #[test]
    fn test_resolves_representation() {
        let program = program_of(&source("pimm / 8", "bits(12)"));

        assert_eq!(
            steps_with(&program, defined(&program), Dir::Forward).unwrap(),
            "(u16(0..32760 by 8) / 8 <-> bits(12)) right.imm12 imm12 pimm",
        );
    }

    #[test]
    fn test_resolves_value_end() {
        let program = program_of(
            "struct Asm { pimm: u16(0..32760 by 8) }
             struct Enc { imm12: bits(12) }
             mapping m (a: Asm) <-> (e: Enc) {
                 Asm { pimm: imm12 * 8 } <-> Enc { imm12 },
             }",
        );

        // The same relation as `imm12: pimm / 8` with its ends the other way
        // round, which the emitter runs the one prim mapping backwards for.
        assert_eq!(
            steps_with(&program, defined(&program), Dir::Forward).unwrap(),
            "(bits(12) * 8 <-> u16(0..32760 by 8)) left.pimm pimm imm12",
        );
    }

    #[test]
    fn test_folds_value_end_chain() {
        let program = program_of(
            "struct Asm { v: u16(1024..2044 by 4) }
             struct Enc { imm8: bits(8) }
             mapping m (a: Asm) <-> (e: Enc) {
                 Asm { v: (imm8 * 4) + 1024 } <-> Enc { imm8 },
             }",
        );

        assert_eq!(
            steps_with(&program, defined(&program), Dir::Forward).unwrap(),
            "((bits(8) * 4) + 1024 <-> u16(1024..2044 by 4)) left.v v imm8",
        );
    }

    #[test]
    fn test_folds_chain() {
        let program = program_of(
            "struct Asm { v: u16(1024..2044 by 4) }
             struct Enc { imm8: bits(8) }
             mapping m (a: Asm) <-> (e: Enc) {
                 Asm { v } <-> Enc { imm8: (v - 1024) / 4 },
             }",
        );

        assert_eq!(
            steps_with(&program, defined(&program), Dir::Forward).unwrap(),
            "((u16(1024..2044 by 4) - 1024) / 4 <-> bits(8)) right.imm8 imm8 v",
        );
    }

    #[test]
    fn test_rejects_inexact_divisor() {
        assert_eq!(
            refusal(&source("pimm / 3", "bits(12)")),
            "pimm: 3 does not divide every value of 0..32760 by 8",
        );
    }

    #[test]
    fn test_rejects_mismatched_result() {
        assert_eq!(
            refusal(&source("pimm / 8", "bits(11)")),
            "the expression gives 0..4095 by 1, and imm12 is declared bits(11)",
        );
    }

    #[test]
    fn test_rejects_arithmetic_outside_field() {
        assert_eq!(
            refusal(
                "struct Asm { pimm: u16(0..32760 by 8) }
                 mapping m (a: Asm) <-> (e: bits(12)) {
                     Asm { pimm } <-> pimm / 8,
                 }"
            ),
            "a call or arithmetic anywhere but a struct field's value is unsupported",
        );
    }

    /// A source declaring a signed operand, the field holding it, and the
    /// mapping between them, with `expr` written at the operand and `ty` its
    /// declared type.
    fn signed(expr: &str, ty: &str) -> String {
        format!(
            "struct Asm {{ imm: {ty} }}
             struct Enc {{ imm7: bits(7) }}
             mapping m (a: Asm) <-> (e: Enc) {{
                 Asm {{ imm: {expr} }} <-> Enc {{ imm7 }},
             }}"
        )
    }

    #[test]
    fn test_resolves_sint() {
        let whole = program_of(&signed("sint(imm7)", "i16(-64..63)"));
        let scaled = program_of(&signed("sint(imm7) * 8", "i16(-512..504 by 8)"));

        assert_eq!(
            steps_with(&whole, defined(&whole), Dir::Forward).unwrap(),
            "(sint(bits(7)) <-> i16(-64..63 by 1)) left.imm imm imm7",
        );
        assert_eq!(
            steps_with(&scaled, defined(&scaled), Dir::Forward).unwrap(),
            "(sint(bits(7)) * 8 <-> i16(-512..504 by 8)) left.imm imm imm7",
        );
    }

    #[test]
    fn test_rejects_sint_outside_field() {
        assert_eq!(
            refusal(
                "struct Enc { imm7: bits(7) }
                 mapping m (a: i16(-64..63)) <-> (e: Enc) {
                     sint(imm7) <-> Enc { imm7 },
                 }"
            ),
            "a call or arithmetic anywhere but a struct field's value is unsupported",
        );
        assert_eq!(
            refusal(&signed("f(sint(imm7))", "i16(-64..63)")),
            "composing f with other maps is unsupported",
        );
    }

    #[test]
    fn test_rejects_composition() {
        assert_eq!(
            refusal(&signed("f(imm7) * 8", "i16(-512..504 by 8)")),
            "composing f with other maps is unsupported",
        );
    }

    #[test]
    fn test_rejects_partial_cast() {
        assert_eq!(
            refusal(
                "struct Asm { imm: i16(-64..63) }
                 struct Enc { imm7: u8(100) }
                 mapping m (a: Asm) <-> (e: Enc) {
                     Asm { imm: sint(imm7) } <-> Enc { imm7 },
                 }"
            ),
            "imm7: sint casts a whole field, and 0..100 by 1 is not one",
        );
    }

    #[test]
    fn test_resolves_unfused() {
        // Each is a map `prim` has no type for, which generation reports.
        let uncast = program_of(&signed("imm7 - 64", "i16(-64..63)"));
        let cast = program_of(
            "struct Asm { raw: bits(7) }
             struct Enc { imm7: bits(7) }
             mapping m (a: Asm) <-> (e: Enc) {
                 Asm { raw } <-> Enc { imm7: sint(raw) + 64 },
             }",
        );
        let composed = program_of(
            "struct Asm { imm: i16(-64..63) }
             struct Enc { v: u16(0..1016 by 8) }
             mapping m (a: Asm) <-> (e: Enc) {
                 Asm { imm: sint(v / 8) } <-> Enc { v },
             }",
        );

        assert_eq!(
            steps_with(&uncast, defined(&uncast), Dir::Forward).unwrap(),
            "(bits(7) - 64 <-> i16(-64..63 by 1)) left.imm imm imm7",
        );
        assert_eq!(
            steps_with(&cast, defined(&cast), Dir::Forward).unwrap(),
            "(sint(bits(7)) + 64 <-> bits(7)) right.imm7 imm7 raw",
        );
        assert_eq!(
            steps_with(&composed, defined(&composed), Dir::Forward).unwrap(),
            "(sint(u16(0..1016 by 8) / 8) <-> i16(-64..63 by 1)) left.imm imm v",
        );
    }

    #[test]
    fn test_rejects_signed_into_field() {
        assert_eq!(
            refusal(
                "struct Asm { imm: i16(-512..504 by 8) }
                 struct Enc { imm7: bits(7) }
                 mapping m (a: Asm) <-> (e: Enc) {
                     Asm { imm } <-> Enc { imm7: imm / 8 },
                 }"
            ),
            "the expression gives -64..63 by 1, and imm7 is declared bits(7)",
        );
    }

    #[test]
    fn test_rejects_mismatched_sint() {
        assert_eq!(
            refusal(&signed("sint(imm7) * 4", "i16(-512..504 by 8)")),
            "the expression gives -256..252 by 4, and imm is declared i16(-512..504 by 8)",
        );
    }

    #[test]
    fn test_rejects_refined_arithmetic() {
        assert_eq!(
            refusal(&source("pimm / 8", "bits(12) where != 0")),
            "imm12 is declared bits(12) where != 0b000000000000, and arithmetic over a refined \
             integer is not supported",
        );
    }

    /// A source declaring a bit number, the two fields holding it, and the
    /// mapping between them, with `expr` written at the bit number and `low`
    /// the low field's declared type.
    fn concat_source(expr: &str, low: &str) -> String {
        format!(
            "struct Tbz {{ imm: bits(6) }}
             struct EncTbz {{ b5: bits(1), b40: {low} }}
             mapping m (a: Tbz) <-> (e: EncTbz) {{
                 Tbz {{ imm: {expr} }} <-> EncTbz {{ b5, b40 }},
             }}"
        )
    }

    #[test]
    fn test_resolves_concat() {
        let program = program_of(&concat_source("b5 ++ b40", "bits(5)"));

        assert_eq!(
            steps_with(&program, defined(&program), Dir::Forward).unwrap(),
            "(bits(1) ++ bits(5) <-> bits(6)) left.imm imm (b5, b40)",
        );
    }

    #[test]
    fn test_resolves_sint_of_concat() {
        let program = program_of(
            "struct Adr { label: i32(-1048576..1048575) }
             struct EncAdr { immlo: bits(2), immhi: bits(19) }
             mapping m (a: Adr) <-> (e: EncAdr) {
                 Adr { label: sint(immhi ++ immlo) } <-> EncAdr { immlo, immhi },
             }",
        );

        assert_eq!(
            steps_with(&program, defined(&program), Dir::Forward).unwrap(),
            "(sint(bits(19) ++ bits(2)) <-> i32(-1048576..1048575 by 1)) left.label label (immhi, immlo)",
        );
    }

    #[test]
    fn test_rejects_partial_concat() {
        assert_eq!(
            refusal(&concat_source("b5 ++ b40", "u8(30)")),
            "(b5, b40): 0..30 by 1 is not a whole field for ++ to concatenate",
        );
    }

    #[test]
    fn test_rejects_wide_concat() {
        assert_eq!(
            refusal(
                "struct A { v: bits(32) }
                 struct E { hi: bits(20), lo: bits(13) }
                 mapping m (a: A) <-> (e: E) {
                     A { v: hi ++ lo } <-> E { hi, lo },
                 }"
            ),
            "(hi, lo): the concatenation's 33 bits exceed the thirty-two an integer holds",
        );
    }

    #[test]
    fn test_rejects_three_part_concat() {
        assert_eq!(
            refusal(
                "struct A { v: bits(3) }
                 struct E { hi: bits(1), mid: bits(1), lo: bits(1) }
                 mapping m (a: A) <-> (e: E) {
                     A { v: hi ++ mid ++ lo } <-> E { hi, mid, lo },
                 }"
            ),
            "(hi, mid, lo): ++ concatenates exactly two fields",
        );
    }

    #[test]
    fn test_spells_concat_in_error() {
        assert_eq!(
            refusal(&concat_source("(b5 ++ b40) / 2", "bits(5)")),
            "b5 ++ b40: 2 does not divide every value of 0..63 by 1",
        );
    }

    #[test]
    fn test_rejects_concat_in_call() {
        assert_eq!(
            refusal(&concat_source("f(b5 ++ b40)", "bits(5)")),
            "composing f with other maps is unsupported",
        );
        assert_eq!(
            refusal(&concat_source("f((b5 ++ b40, b5))", "bits(5)")),
            "a call or arithmetic in another step's argument is unsupported",
        );
    }

    #[test]
    fn test_rejects_concat_outside_field() {
        assert_eq!(
            refusal(
                "struct EncTbz { b5: bits(1), b40: bits(5) }
                 mapping m (a: bits(6)) <-> (e: EncTbz) {
                     b5 ++ b40 <-> EncTbz { b5, b40 },
                 }"
            ),
            "a call or arithmetic anywhere but a struct field's value is unsupported",
        );
    }

    /// The totality laws `mapping` has a body for.
    fn totality_laws(mapping: &DeclMapping) -> Vec<Law> {
        let properties = properties(&Program::new(), mapping).unwrap();
        let mut laws = Vec::new();
        for body in properties.bodies() {
            if body.law.is_totality() {
                laws.push(body.law);
            }
        }
        laws
    }

    #[test]
    fn test_declared_totality() {
        let m = mapping(
            "mapping m (asm: A) <-> total (enc: E) {
                A { xd, xn } <-> E { rn: f(xn), rd: f(xd) },
            }",
        );

        // Going from `enc` to `asm` runs `f` backward, from `rn` to `xn`.
        assert_eq!(totality_laws(&m), [Law::TotalBackward]);
        assert_eq!(
            arms_of(&m, Law::TotalBackward),
            "E { rn: f(xn), rd: f(xd) }\n  f total_backward rn\n  f total_backward rd",
        );
    }

    #[test]
    fn test_undeclared_totality() {
        assert_eq!(totality_laws(&mapping(WIRING)), []);
    }
}
