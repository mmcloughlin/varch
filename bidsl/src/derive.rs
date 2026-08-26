//! Derivations over one clause.

use crate::bi::{Call, Clause, Dir, Ident, Positioned, Side, Value, ValueField, ValueKind};
use crate::diag::Error;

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
    /// The call's value, under a name the clause supplies.
    ///
    /// For example, a call filling a struct field takes the field's name.
    pub value: Value,
    /// The call's other end.
    pub arg: &'a Value,
}

impl Step<'_> {
    /// The value this call reads, running in `dir`.
    pub fn input(&self, dir: Dir) -> &Value {
        if self.side == dir.input() {
            &self.value
        } else {
            self.arg
        }
    }

    /// The value this call produces, running in `dir`.
    pub fn output(&self, dir: Dir) -> &Value {
        if self.side == dir.input() {
            self.arg
        } else {
            &self.value
        }
    }
}

/// The calls in `clause`, in the order `dir` has to run them.
///
/// Calls on the end being read come first, since the end being built depends on
/// them.
pub fn steps(clause: &Clause, dir: Dir) -> Result<Vec<Step<'_>>, Error> {
    let mut steps = Vec::new();
    for side in [dir.input(), dir.output()] {
        steps.extend(StepWalk::new(side).run(&clause.x.on(side).value)?);
    }
    Ok(steps)
}

/// A walk over one end of a clause, collecting the calls on it.
struct StepWalk<'a> {
    side: Side,
    steps: Vec<Step<'a>>,
}

impl<'a> StepWalk<'a> {
    fn new(side: Side) -> Self {
        Self {
            side,
            steps: Vec::new(),
        }
    }

    fn run(mut self, value: &'a Value) -> Result<Vec<Step<'a>>, Error> {
        self.value(value)?;
        Ok(self.steps)
    }

    /// Collect the calls under `value`, which is a whole end or a tuple
    /// element rather than a struct field.
    fn value(&mut self, value: &'a Value) -> Result<(), Error> {
        match &value.x {
            ValueKind::Struct(s) => s.fields.iter().try_for_each(|f| self.field(f)),
            ValueKind::Tuple(elems) => elems.iter().try_for_each(|e| self.value(e)),
            ValueKind::Call(_) => Err(Error::new(
                value.pos,
                "a call may only appear as a struct field's value",
            )),
            ValueKind::Var(_)
            | ValueKind::BitsLit(_)
            | ValueKind::Variant(_)
            | ValueKind::Default(_) => Ok(()),
        }
    }

    /// Collect the calls under `field`. A call written as the field's value
    /// takes the field's name.
    fn field(&mut self, field: &'a ValueField) -> Result<(), Error> {
        // A field named alone carries a variable of that name.
        let Some(value) = &field.value else {
            return Ok(());
        };
        if let ValueKind::Call(call) = &value.x {
            return self.step(call, &field.name);
        }
        self.value(value)
    }

    /// Record `call`, which fills the field `at`.
    fn step(&mut self, call: &'a Call, at: &Ident) -> Result<(), Error> {
        reject_calls(&call.arg)?;
        self.steps.push(Step {
            mapping: &call.mapping,
            side: self.side,
            value: Positioned::new(at.pos(), ValueKind::Var(at.clone())),
            arg: &call.arg,
        });
        Ok(())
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
    use crate::bi::{Body, DeclKind, DeclMapping};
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
        let Body::Clauses(clauses) = &mapping.body else {
            panic!("expected a clause body");
        };
        Ok(steps(&clauses[0], dir)?
            .iter()
            .map(render)
            .collect::<Vec<_>>()
            .join("\n"))
    }

    /// One step as `<mapping> <side>.<value> <arg>`.
    fn render(step: &Step<'_>) -> String {
        format!(
            "{} {}.{} {}",
            step.mapping,
            step.side,
            show(&step.value),
            show(step.arg),
        )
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
    fn test_call_takes_its_field_name() {
        let m = mapping(WIRING);
        let expected = "f right.rn xn\nf right.rd xd";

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
            "f left.p x\ng right.q y",
        );
        assert_eq!(
            steps_of(&m, Dir::Backward).unwrap(),
            "g right.q y\nf left.p x",
        );
    }

    #[test]
    fn test_nested_call_takes_the_inner_field_name() {
        let m = mapping(
            "mapping m (a: A) <-> (b: B) {
                a <-> B { p: C { q: f(x) } },
            }",
        );

        assert_eq!(steps_of(&m, Dir::Forward).unwrap(), "f right.q x");
    }

    #[test]
    fn test_call_argument_may_be_a_struct() {
        let m = mapping(
            "mapping m (a: A) <-> (b: B) {
                a <-> B { p: f(C { u, v }) },
            }",
        );

        assert_eq!(steps_of(&m, Dir::Forward).unwrap(), "f right.p C { .. }");
    }

    #[test]
    fn test_rejects_call_at_a_tuple_position() {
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
    fn test_rejects_call_in_a_call_argument() {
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
}
