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
    // Every name the modules declare, and which one declares it.
    decls: IndexMap<String, FileId>,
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
            decls: IndexMap::new(),
        };
        let id = program
            .add_text(bi::BUILTINS_MODULE, PRELUDE_SRC)
            .expect("the vendored prelude is valid");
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
        self.insert(name, Origin::Path(path), ast)?;
        Ok(id)
    }

    /// Parse `text` and add it as the module `name`.
    pub fn add_text(&mut self, name: &str, text: &str) -> Result<FileId> {
        let id = self.next_id(name)?;
        let ast = Parser::new(id)
            .parse(text)
            .with_context(|| format!("parsing module {name}"))?;
        self.insert(name, Origin::Synthetic, ast)?;
        Ok(id)
    }

    /// Add the module `name` from an AST rather than from source.
    pub fn add_ast(&mut self, name: &str, ast: bi::File) -> Result<FileId> {
        let id = self.next_id(name)?;
        self.insert(name, Origin::Synthetic, ast)?;
        Ok(id)
    }

    /// The id the next file takes, unless `name` is already taken.
    fn next_id(&self, name: &str) -> Result<FileId> {
        if self.files.contains_key(name) {
            bail!("module {name} is declared by more than one file");
        }
        Ok(FileId::new(self.files.len()))
    }

    /// Add the module `name`, indexing every name it declares.
    ///
    /// A name two modules both declare is reported here, where both are in
    /// view.
    fn insert(&mut self, name: &str, origin: Origin, ast: bi::File) -> Result<()> {
        let id = FileId::new(self.files.len());
        for decl in &ast.decls {
            let declared = decl.x.name();
            if let Some(prior) = self.decls.get(declared.as_str()) {
                // The module being added is not in `files` yet, so a name it
                // declares twice cannot be named by lookup the way an earlier
                // module's can.
                if *prior == id {
                    bail!("{declared} is declared twice by {name}");
                }
                bail!(
                    "{declared} is declared by both {} and {name}",
                    self.name(*prior),
                );
            }
            self.decls.insert(declared.to_string(), id);
        }
        self.files.insert(name.to_string(), Module { origin, ast });
        Ok(())
    }

    /// The module declaring `name`, absent where nothing does.
    pub fn declaring_module(&self, name: &str) -> Option<&str> {
        self.decls.get(name).map(|id| self.name(*id))
    }

    /// The declaration binding `name`, absent where nothing does.
    pub fn decl(&self, name: &str) -> Option<&bi::DeclKind> {
        self.module(*self.decls.get(name)?).ast.decl(name)
    }

    /// Reports whether the mapping `name` is defined outside bidsl.
    pub fn is_extern(&self, name: &str) -> bool {
        self.decl(name).is_some_and(bi::DeclKind::is_extern)
    }

    /// The module `id` names.
    pub fn module(&self, id: FileId) -> &Module {
        &self.files[id.index()]
    }

    /// The module added under `name`, absent where nothing was.
    pub fn id(&self, name: &str) -> Option<FileId> {
        self.files.get_index_of(name).map(FileId::new)
    }

    /// The name `id` is imported by.
    pub fn name(&self, id: FileId) -> &str {
        self.files
            .get_index(id.index())
            .expect("a file id indexes the program that issued it")
            .0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_indexes_prelude() {
        let program = Program::new();

        assert_eq!(
            program.declaring_module("encdec_u8max"),
            Some(bi::BUILTINS_MODULE),
        );
        assert_eq!(program.declaring_module("Gpr"), None);
    }

    #[test]
    fn test_indexes_declaration_kinds() {
        let mut program = Program::new();
        program
            .add_text(
                "operands",
                "struct Gpr { index: bits(5) }
                 enum Shift { Lsl }
                 mapping encdec_gpr (reg: Gpr) <-> (r: bits(5)) { Gpr { index: r } <-> r, }",
            )
            .unwrap();

        for name in ["Gpr", "Shift", "encdec_gpr"] {
            assert_eq!(program.declaring_module(name), Some("operands"), "{name}");
        }
    }

    #[test]
    fn test_finds_declaration() {
        let program = Program::new();

        let decl = program.decl("encdec_u8max").unwrap();

        assert!(decl.is_extern());
        assert!(program.decl("Gpr").is_none());
    }

    #[test]
    fn test_reports_clash_across_modules() {
        let mut program = Program::new();
        program
            .add_text("a", "struct Gpr { index: bits(5) }")
            .unwrap();

        let err = program
            .add_text("b", "struct Gpr { index: bits(5) }")
            .unwrap_err();

        assert_eq!(err.to_string(), "Gpr is declared by both a and b");
    }

    #[test]
    fn test_reports_clash_within_module() {
        let mut program = Program::new();

        let err = program
            .add_text("a", "struct Gpr { index: bits(5) } enum Gpr { Lsl }")
            .unwrap_err();

        assert_eq!(err.to_string(), "Gpr is declared twice by a");
    }
}
