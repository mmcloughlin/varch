//! Dumping the properties each mapping is claimed to have.

use std::fmt::{self, Write};

use crate::bi::Side;
use crate::derive::{Arm, Cond, LawBody, Properties, RefinedFact};
use crate::print::Printer;

/// Writes what a module's mappings claim, for inspection.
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

    /// Write each mapping's properties, separated by a blank line.
    pub fn mappings(&mut self, mappings: &[Properties]) -> fmt::Result {
        for (index, properties) in mappings.iter().enumerate() {
            if index > 0 {
                writeln!(self.out)?;
            }
            self.mapping(properties)?;
        }
        Ok(())
    }

    fn mapping(&mut self, properties: &Properties) -> fmt::Result {
        writeln!(self.out, "{}", properties.mapping())?;
        self.out.indent();
        for side in Side::both() {
            self.preferred(properties.preferred(side), side)?;
        }
        for body in properties.bodies() {
            self.law(body)?;
        }
        self.out.dedent();
        Ok(())
    }

    /// What the `side` end prefers, clause by clause, where it prefers
    /// anything.
    fn preferred(&mut self, arms: &[Arm<Cond>], side: Side) -> fmt::Result {
        if arms.is_empty() {
            return Ok(());
        }
        writeln!(self.out, "preferred_{side}")?;
        self.out.indent();
        for arm in arms {
            writeln!(self.out, "{}", arm.pattern.x)?;
            self.out.indent();
            for cond in &arm.items {
                match cond {
                    Cond::Equals(defaulted) => {
                        writeln!(self.out, "{side}{} == {}", defaulted.at, defaulted.value.x)?;
                    }
                    Cond::Callee(callee) => {
                        writeln!(
                            self.out,
                            "callee {} preferred_{} {}",
                            callee.callee, callee.side, callee.value.x,
                        )?;
                    }
                }
            }
            self.out.dedent();
        }
        self.out.dedent();
        Ok(())
    }

    /// One law and what its proof cites.
    fn law(&mut self, body: &LawBody) -> fmt::Result {
        let law = body.law;
        writeln!(self.out, "{law}")?;
        self.out.indent();
        for fact in &body.facts {
            match fact {
                RefinedFact::ViewOfLiteral(literal) => {
                    writeln!(
                        self.out,
                        "literal {}{} {}",
                        law.builds(),
                        literal.at,
                        literal.lit,
                    )?;
                }
                RefinedFact::ValueOfView(at) => {
                    writeln!(self.out, "refined {}{at}", law.subject())?;
                }
            }
        }
        for arm in &body.arms {
            writeln!(self.out, "{}", arm.pattern.x)?;
            self.out.indent();
            for cite in &arm.items {
                writeln!(
                    self.out,
                    "callee {} {} {}",
                    cite.callee, cite.law, cite.value.x,
                )?;
            }
            self.out.dedent();
        }
        self.out.dedent();
        Ok(())
    }
}
