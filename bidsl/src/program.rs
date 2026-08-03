//! The modules a compilation runs over.

use std::path::PathBuf;

use anyhow::{Result, bail};
use indexmap::IndexMap;

use crate::bi;
use crate::parse::Parser;
use crate::source::FileId;

/// One module of a program.
#[derive(Debug, Clone)]
pub struct Module {
    pub origin: Origin,
    pub ast: bi::File,
}

/// Where a module's tree came from.
///
/// A message names a module by its path where it has one, and by the name it
/// was added under otherwise.
#[derive(Debug, Clone)]
pub enum Origin {
    /// Parsed from the source file at this path.
    Path(PathBuf),
    /// Built in memory, by a generator or by reading a serialized tree.
    Synthetic,
}

/// The modules compiled together.
#[derive(Debug, Clone, Default)]
pub struct Program {
    // A file's id is its index here, so files are only ever appended.
    files: IndexMap<String, Module>,
}

impl Program {
    /// A program with no files.
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse `path` and add it as the module `name`.
    pub fn add_source(&mut self, name: &str, path: PathBuf) -> Result<FileId> {
        let ast = Parser::new().parse_file(&path)?;
        self.insert(name, Origin::Path(path), ast)
    }

    /// Add the module `name` from an AST rather than a source file.
    pub fn add_ast(&mut self, name: &str, ast: bi::File) -> Result<FileId> {
        self.insert(name, Origin::Synthetic, ast)
    }

    fn insert(&mut self, name: &str, origin: Origin, ast: bi::File) -> Result<FileId> {
        if self.files.contains_key(name) {
            bail!("module {name} is declared by more than one file");
        }
        let (index, _) = self
            .files
            .insert_full(name.to_string(), Module { origin, ast });
        Ok(FileId::new(index))
    }

    /// The module `id` names.
    pub fn module(&self, id: FileId) -> &Module {
        &self.files[id.index()]
    }

    /// The name `id` is imported by.
    pub fn name(&self, id: FileId) -> &str {
        self.files
            .get_index(id.index())
            .expect("a file id indexes the program that issued it")
            .0
    }

    /// Reports whether any module imports the builtins runtime.
    pub fn imports_builtins(&self) -> bool {
        self.files
            .values()
            .any(|module| module.ast.imports_builtins())
    }
}
