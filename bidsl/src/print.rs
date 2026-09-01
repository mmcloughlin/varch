//! Formatted output, one module per rendering.

use std::fmt::{self, Write};

pub mod bi;
pub mod uni;

/// Formatted text output, shared by every rendering.
#[derive(Debug)]
pub struct Printer<W: Write> {
    writer: W,
    indent: usize,
}

impl<W: Write> Write for Printer<W> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.writer.write_str(s)
    }
}

impl<W: Write> Printer<W> {
    pub fn new(writer: W) -> Self {
        Self { writer, indent: 0 }
    }

    /// Write the indentation a line at the current depth begins with.
    pub(crate) fn write_indent(&mut self) -> fmt::Result {
        for _ in 0..self.indent {
            write!(self.writer, "    ")?;
        }
        Ok(())
    }

    /// Open a level of indentation.
    pub(crate) fn indent(&mut self) {
        self.indent += 1;
    }

    /// Close a level of indentation.
    pub(crate) fn dedent(&mut self) {
        self.indent -= 1;
    }
}
