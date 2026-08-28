//! The modules a compilation runs over.

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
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
    /// Read from the source file at this path.
    Path(PathBuf),
    /// Held in memory: a generated tree, a deserialized one, or source text.
    Synthetic,
}

/// The bidsl declarations of the builtins runtime, vendored from the
/// `bidsl-builtins` crate.
///
/// Every program holds these, so a call to a builtin resolves to a declaration
/// with ends and types rather than to a name the emitter recognises.
const PRELUDE_SRC: &str = include_str!("../builtins/prelude.bi");

/// The modules compiled together.
///
/// The builtins prelude module is added automatically.
#[derive(Debug, Clone)]
pub struct Program {
    // A file's id is its index here, so files are only ever appended.
    files: IndexMap<String, Module>,
}

impl Default for Program {
    fn default() -> Self {
        Self::new()
    }
}

impl Program {
    /// A program holding the builtins prelude alone.
    pub fn new() -> Self {
        let mut program = Self {
            files: IndexMap::new(),
        };
        let id = program
            .add_text(bi::BUILTINS_MODULE, PRELUDE_SRC)
            .expect("the vendored prelude parses");
        assert_eq!(id, FileId::new(0), "the prelude is the first module");
        program
    }

    /// Read and parse `path`, and add it as the module `name`.
    pub fn add_file(&mut self, name: &str, path: PathBuf) -> Result<FileId> {
        let text =
            fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        let id = self.next_id(name)?;
        let ast = Parser::new(id)
            .parse(&text)
            .with_context(|| format!("parsing {}", path.display()))?;
        self.insert(name, Origin::Path(path), ast);
        Ok(id)
    }

    /// Parse `text` and add it as the module `name`.
    pub fn add_text(&mut self, name: &str, text: &str) -> Result<FileId> {
        let id = self.next_id(name)?;
        let ast = Parser::new(id)
            .parse(text)
            .with_context(|| format!("parsing module {name}"))?;
        self.insert(name, Origin::Synthetic, ast);
        Ok(id)
    }

    /// Add the module `name` from an AST rather than from source.
    pub fn add_ast(&mut self, name: &str, ast: bi::File) -> Result<FileId> {
        let id = self.next_id(name)?;
        self.insert(name, Origin::Synthetic, ast);
        Ok(id)
    }

    /// The id the next file takes, unless `name` is already taken.
    fn next_id(&self, name: &str) -> Result<FileId> {
        if self.files.contains_key(name) {
            bail!("module {name} is declared by more than one file");
        }
        Ok(FileId::new(self.files.len()))
    }

    fn insert(&mut self, name: &str, origin: Origin, ast: bi::File) {
        self.files.insert(name.to_string(), Module { origin, ast });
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
