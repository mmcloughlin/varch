//! The modules a compilation runs over.

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use indexmap::IndexMap;

use crate::bi;
use crate::diag::Reported;
use crate::parse::Parser;
use crate::source::{FileId, Files, Origin};
use crate::types::Type;

/// The modules compiled together.
#[derive(Debug, Clone, Default)]
pub struct Program {
    files: Files,
    // The tree of each file that parsed, by its id.
    modules: IndexMap<FileId, bi::File>,
    // Every name the modules declare, and which one declares it.
    decls: IndexMap<String, FileId>,
}

impl Program {
    /// A program with no modules.
    pub fn new() -> Self {
        Self::default()
    }

    /// The source files this program was built from.
    pub fn files(&self) -> &Files {
        &self.files
    }

    /// Read and parse `path`, and add it as the module `name`.
    pub fn add_file(&mut self, name: &str, path: PathBuf) -> Result<FileId> {
        let text =
            fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        self.add_parsed(name, Origin::Path(path), &text)
    }

    /// Parse `text` and add it as the module `name`.
    pub fn add_text(&mut self, name: &str, text: &str) -> Result<FileId> {
        self.add_parsed(name, Origin::Synthetic, text)
    }

    /// Add the module `name` from an AST rather than from source.
    pub fn add_ast(&mut self, name: &str, ast: bi::File) -> Result<FileId> {
        let id = self.files.add(name, Origin::Synthetic)?;
        self.insert(id, name, ast)?;
        Ok(id)
    }

    /// Parse `text` as the module `name`, read from `origin`.
    fn add_parsed(&mut self, name: &str, origin: Origin, text: &str) -> Result<FileId> {
        // Register before parsing, so a parse error can refer to the file.
        let id = self.files.add(name, origin)?;
        let ast = Parser::new(id).parse(text).reported(&self.files)?;
        self.insert(id, name, ast)?;
        Ok(id)
    }

    /// Add the module `id`, indexing every name it declares.
    ///
    /// A name two modules both declare is reported here, where both are in
    /// view.
    fn insert(&mut self, id: FileId, name: &str, ast: bi::File) -> Result<()> {
        for decl in &ast.decls {
            let declared = decl.x.name();
            if bi::is_reserved(declared.as_str()) {
                bail!("{name}: {declared} is reserved");
            }
            if let Some(prior) = self.decls.get(declared.as_str()) {
                if *prior == id {
                    bail!("{declared} is declared twice by {name}");
                }
                bail!(
                    "{declared} is declared by both {} and {name}",
                    self.files.name(*prior),
                );
            }
            self.decls.insert(declared.to_string(), id);
        }
        self.modules.insert(id, ast);
        Ok(())
    }

    /// The module declaring `name`.
    pub fn declaring_module(&self, name: &str) -> Option<&str> {
        self.decls.get(name).map(|id| self.name(*id))
    }

    /// The declaration binding `name`.
    pub fn decl(&self, name: &str) -> Option<&bi::DeclKind> {
        self.module(*self.decls.get(name)?).decl(name)
    }

    /// The declared type of `field` in the struct `name`.
    pub fn field_ty(&self, name: &bi::Ident, field: &bi::Ident) -> Option<&Type> {
        let bi::DeclKind::Struct(s) = self.decl(name.as_str())? else {
            return None;
        };
        s.fields.iter().find(|f| f.name == *field).map(|f| &f.ty)
    }

    /// The parsed tree of module `id`.
    pub fn module(&self, id: FileId) -> &bi::File {
        self.modules
            .get(&id)
            .expect("a file id indexes a module the program added")
    }

    /// The id of the module added under `name`.
    pub fn id(&self, name: &str) -> Option<FileId> {
        self.files.id(name)
    }

    /// The name `id` is imported by.
    pub fn name(&self, id: FileId) -> &str {
        self.files.name(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(program.declaring_module("Missing"), None);
    }

    #[test]
    fn test_finds_declaration() {
        let mut program = Program::new();
        program
            .add_text(
                "leaves",
                "extern mapping encdec_opaque (x: bits(8)) <-> (y: bits(8));",
            )
            .unwrap();

        let decl = program.decl("encdec_opaque").unwrap();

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

    #[test]
    fn test_reports_reserved_name() {
        let mut program = Program::new();

        let err = program
            .add_text("a", "mapping sint (b: bits(8)) <-> (i: i16(-128..127)) {}")
            .unwrap_err();

        assert_eq!(err.to_string(), "a: sint is reserved");
    }
}
