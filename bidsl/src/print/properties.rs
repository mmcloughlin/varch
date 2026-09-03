//! Dumping the properties each mapping is claimed to have.

use std::fmt::{self, Write};

use strum::VariantArray;

use crate::derive::{Cite, Law, Properties, RefinedFact};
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
        for law in Law::VARIANTS {
            self.law(properties, *law)?;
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
                Cite::CalleeLaw { mapping, at } => {
                    writeln!(
                        self.out,
                        "callee {mapping} left{} right{}",
                        at.left, at.right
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
                Cite::Refined(RefinedFact::LiteralOfView(at)) => {
                    writeln!(self.out, "refined {}{at}", law.subject())?;
                }
            }
        }
        self.out.dedent();
        Ok(())
    }
}
