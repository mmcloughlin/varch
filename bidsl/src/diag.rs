//! Compiler diagnostics.

use std::fmt;

use anyhow::anyhow;

use crate::program::{Origin, Program};
use crate::source::Pos;

/// A compiler error, at the position of the syntax that caused it.
#[derive(Debug, Clone)]
pub struct Error {
    pub message: String,
    pub pos: Pos,
}

impl Error {
    /// An error about the syntax at `pos`.
    pub fn new(pos: Pos, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            pos,
        }
    }

    /// This error as one line, named against `program`.
    pub fn report(&self, program: &Program) -> String {
        format!("{}: {}", location(program, self.pos), self.message)
    }
}

impl From<fmt::Error> for Error {
    fn from(_: fmt::Error) -> Self {
        Self::new(Pos::Unknown, "formatting failed")
    }
}

/// A compiler result, ready to propagate as an `anyhow` error.
pub trait Reported<T> {
    /// This result with its error named against `program`.
    fn reported(self, program: &Program) -> anyhow::Result<T>;
}

impl<T> Reported<T> for Result<T, Error> {
    fn reported(self, program: &Program) -> anyhow::Result<T> {
        self.map_err(|error| anyhow!("{}", error.report(program)))
    }
}

/// Where a piece of syntax is, as it opens a reported line.
fn location(program: &Program, pos: Pos) -> String {
    match pos {
        Pos::Loc(loc) => {
            let file = match &program.module(loc.file).origin {
                Origin::Path(path) => path.display().to_string(),
                Origin::Synthetic => program.name(loc.file).to_string(),
            };
            format!("{file}:{}:{}", loc.line_col.line, loc.line_col.col)
        }
        Pos::Synthetic => "<generated>".to_string(),
        Pos::Unknown => "<unknown>".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::source::FileId;

    /// The position of the first declaration in `id`.
    fn first_decl(program: &Program, id: FileId) -> Pos {
        program.module(id).ast.decls[0].pos
    }

    #[test]
    fn test_renders_file_path() {
        let mut program = Program::new();
        let id = program
            .add_file("pair", PathBuf::from("tests/cases/struct.bi"))
            .unwrap();
        let error = Error::new(first_decl(&program, id), "nothing declares Pair");

        assert_eq!(
            error.report(&program),
            "tests/cases/struct.bi:1:1: nothing declares Pair"
        );
    }

    #[test]
    fn test_renders_module_name() {
        let mut program = Program::new();
        let id = program
            .add_text("pair", "struct Pair {\n    x: bits(8),\n}")
            .unwrap();
        let error = Error::new(first_decl(&program, id), "nothing declares Pair");

        assert_eq!(error.report(&program), "pair:1:1: nothing declares Pair");
    }

    #[test]
    fn test_renders_synthetic_and_unknown() {
        let program = Program::new();

        assert_eq!(
            Error::new(Pos::Synthetic, "asmgen built this").report(&program),
            "<generated>: asmgen built this"
        );
        assert_eq!(
            Error::new(Pos::Unknown, "the json dropped it").report(&program),
            "<unknown>: the json dropped it"
        );
    }
}
