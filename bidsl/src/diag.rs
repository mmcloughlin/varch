//! Compiler diagnostics.

use std::fmt;

use anyhow::anyhow;

use crate::files::{Files, Origin};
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

    /// This error as one line.
    pub fn report(&self, files: &Files) -> String {
        format!("{}: {}", location(files, self.pos), self.message)
    }
}

/// An error about the syntax at `pos`.
macro_rules! diag {
    ($pos:expr, $($arg:tt)*) => {
        $crate::diag::Error::new($pos, format!($($arg)*))
    };
}

/// Return an error about the syntax at `pos`.
macro_rules! fail {
    ($pos:expr, $($arg:tt)*) => {
        return Err($crate::diag::diag!($pos, $($arg)*))
    };
}

pub(crate) use {diag, fail};

impl From<fmt::Error> for Error {
    fn from(_: fmt::Error) -> Self {
        Self::new(Pos::Unknown, "formatting failed")
    }
}

/// A compiler result, ready to propagate as an `anyhow` error.
pub trait Reported<T> {
    /// This result with its error reported against `files`.
    fn reported(self, files: &Files) -> anyhow::Result<T>;
}

impl<T> Reported<T> for Result<T, Error> {
    fn reported(self, files: &Files) -> anyhow::Result<T> {
        self.map_err(|error| anyhow!("{}", error.report(files)))
    }
}

/// Where a piece of syntax is, as it opens a reported line.
fn location(files: &Files, pos: Pos) -> String {
    match pos {
        Pos::Loc(loc) => {
            let file = match files.origin(loc.file) {
                Origin::Path(path) => path.display().to_string(),
                Origin::Synthetic => files.name(loc.file).to_string(),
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
    use crate::program::Program;
    use crate::source::FileId;

    /// The position of the first declaration in `id`.
    fn first_decl(program: &Program, id: FileId) -> Pos {
        program.module(id).decls[0].pos
    }

    #[test]
    fn test_renders_file_path() {
        let mut program = Program::new();
        let id = program
            .add_file("pair", PathBuf::from("tests/cases/struct.bi"))
            .unwrap();
        let error = Error::new(first_decl(&program, id), "nothing declares Pair");

        assert_eq!(
            error.report(program.files()),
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

        assert_eq!(
            error.report(program.files()),
            "pair:1:1: nothing declares Pair"
        );
    }

    #[test]
    fn test_renders_synthetic_and_unknown() {
        let program = Program::new();

        assert_eq!(
            Error::new(Pos::Synthetic, "asmgen built this").report(program.files()),
            "<generated>: asmgen built this"
        );
        assert_eq!(
            Error::new(Pos::Unknown, "the json dropped it").report(program.files()),
            "<unknown>: the json dropped it"
        );
    }
}
