//! Dumping what must hold of each mapping.

use std::fmt::{self, Write};

use strum::VariantArray;

use crate::derive::{Analysis, Cite, Law, RefinedFact};
use crate::print::Printer;

/// Writes the derivations a module's mappings owe, for inspection.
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

    /// Write each mapping's derivations, separated by a blank line.
    pub fn analyses(&mut self, analyses: &[Analysis]) -> fmt::Result {
        for (index, analysis) in analyses.iter().enumerate() {
            if index > 0 {
                writeln!(self.out)?;
            }
            self.analysis(analysis)?;
        }
        Ok(())
    }

    fn analysis(&mut self, analysis: &Analysis) -> fmt::Result {
        writeln!(self.out, "{}", analysis.mapping())?;
        self.out.indent();
        for law in Law::VARIANTS {
            self.law(analysis, *law)?;
        }
        self.out.dedent();
        Ok(())
    }

    /// One law, and a line per fact its body leans on.
    fn law(&mut self, analysis: &Analysis, law: Law) -> fmt::Result {
        writeln!(self.out, "{law}")?;
        self.out.indent();
        for cite in analysis.cites(law) {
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
