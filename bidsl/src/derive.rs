//! Derivations over one clause.

use std::fmt;

use indexmap::IndexMap;

use crate::bi::{Call, Clause, Dir, Ends, Ident, Side, Value, ValueField, ValueKind};
use crate::diag::Error;

/// One member of a value: a named struct field, or a tuple position.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Member {
    Named(Ident),
    Unnamed(usize),
}

/// Where a value sits in one end of a clause.
///
/// The whole end is the empty path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Path(Vec<Member>);

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for member in &self.0 {
            match member {
                Member::Named(name) => write!(f, ".{name}")?,
                Member::Unnamed(index) => write!(f, ".{index}")?,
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
        let read = self.ends.on(dir.input()).calls.iter();
        let built = self.ends.on(dir.output()).calls.iter();
        read.chain(built)
    }

    /// Where `var` sits in the `side` end.
    pub fn path(&self, var: &Ident, side: Side) -> Result<&Path, Error> {
        self.ends.on(side).vars.get(var).ok_or_else(|| {
            Error::new(
                var.pos(),
                format!("{var} is at no position of the {side} end"),
            )
        })
    }
}

/// Where each part of one end sits.
#[derive(Debug, Default)]
struct EndSites<'a> {
    calls: Vec<Step<'a>>,
    vars: IndexMap<Ident, Path>,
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
            ValueKind::Tuple(elems) => elems.iter().enumerate().try_for_each(|(index, e)| {
                self.within(Member::Unnamed(index), |walk| walk.value(e))
            }),
            ValueKind::Call(_) => Err(Error::new(
                value.pos,
                "a call may only appear as a struct field's value",
            )),
            ValueKind::BitsLit(_) | ValueKind::Variant(_) | ValueKind::Default(_) => Ok(()),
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
            .path(&Ident::synthetic(var), side)?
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
    fn test_rejects_name_at_no_position() {
        let m = mapping(WIRING);

        // The call at `rn` occupies that position, not its argument.
        assert_eq!(
            path_of(&m, "xn", Side::Right).unwrap_err().message,
            "xn is at no position of the right end",
        );
    }
}
