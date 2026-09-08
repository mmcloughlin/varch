//! Printing structured text output.

use std::fmt::{self, Write};

pub mod bi;
pub mod properties;
pub mod uni;

/// Printer for structured text output.
#[derive(Debug)]
pub(crate) struct Printer<W: Write> {
    writer: W,
    indent: usize,
    // Whether the next character written opens a line.
    at_line_start: bool,
}

impl<W: Write> Write for Printer<W> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for (i, line) in s.split('\n').enumerate() {
            if i > 0 {
                self.writer.write_char('\n')?;
                self.at_line_start = true;
            }
            if line.is_empty() {
                continue;
            }
            self.open_line()?;
            self.writer.write_str(line)?;
        }
        Ok(())
    }
}

impl<W: Write> Printer<W> {
    pub(crate) fn new(writer: W) -> Self {
        Self {
            writer,
            indent: 0,
            at_line_start: true,
        }
    }

    /// Open a level of indentation.
    pub(crate) fn indent(&mut self) {
        self.indent += 1;
    }

    /// Close a level of indentation.
    pub(crate) fn dedent(&mut self) {
        self.indent = self
            .indent
            .checked_sub(1)
            .expect("every dedent closes a level some indent opened");
    }

    /// Write the indentation a line begins with, where nothing has been
    /// written to it yet.
    fn open_line(&mut self) -> fmt::Result {
        if !self.at_line_start {
            return Ok(());
        }
        for _ in 0..self.indent {
            self.writer.write_str("    ")?;
        }
        self.at_line_start = false;
        Ok(())
    }
}
