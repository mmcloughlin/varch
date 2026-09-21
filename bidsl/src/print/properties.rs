//! Dumping the properties each mapping is claimed to have.

use std::fmt::{self, Write};

use strum::VariantArray;

use crate::bi::Side;
use crate::derive::{Cite, Cond, Law, Properties, RefinedFact};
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
        self.prefers(properties)?;
        for law in Law::VARIANTS {
            self.law(properties, *law)?;
        }
        self.out.dedent();
        Ok(())
    }

    /// What the mapping's ends prefer, where either of them prefers anything.
    fn prefers(&mut self, properties: &Properties) -> fmt::Result {
        let conds = Side::both().map(|side| (side, properties.preferred(side)));
        if conds.iter().all(|(_, conds)| conds.is_empty()) {
            return Ok(());
        }
        writeln!(self.out, "prefers")?;
        self.out.indent();
        for (side, conds) in conds {
            for Cond::Equals(defaulted) in conds {
                writeln!(self.out, "{side}{} == {}", defaulted.at, defaulted.value.x)?;
            }
        }
        self.out.dedent();
        Ok(())
    }

    /// One law, and a line per fact its body leans on.
    fn law(&mut self, properties: &Properties, law: Law) -> fmt::Result {
        writeln!(self.out, "{law}")?;
        self.out.indent();
        for cite in properties.cites(law) {
            match cite {
                Cite::CalleeLaw(callee) => {
                    writeln!(
                        self.out,
                        "callee {} {} left{} right{}",
                        callee.callee, callee.law, callee.at.left, callee.at.right,
                    )?;
                }
                Cite::Refined(RefinedFact::ViewOfLiteral(literal)) => {
                    writeln!(
                        self.out,
                        "literal {}{} {}",
                        law.builds(),
                        literal.at,
                        literal.lit,
                    )?;
                }
                Cite::Refined(RefinedFact::ValueOfView(at)) => {
                    writeln!(self.out, "refined {}{at}", law.subject())?;
                }
            }
        }
        self.out.dedent();
        Ok(())
    }
}
