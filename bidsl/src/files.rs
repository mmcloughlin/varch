//! The source files of a compilation.

use std::path::PathBuf;

use anyhow::{Result, bail};
use indexmap::IndexMap;

use crate::source::FileId;

/// Where a module's tree came from.
#[derive(Debug, Clone)]
pub enum Origin {
    /// Read from the source file at this path.
    Path(PathBuf),
    /// Held in memory: a generated tree, a deserialized one, or source text.
    Synthetic,
}

/// Where each source file of a compilation came from.
#[derive(Debug, Clone, Default)]
pub struct Files {
    // A file's id is its index here, so files are only ever appended.
    files: IndexMap<String, Origin>,
}

impl Files {
    /// A table with no files.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register the module `name`, returning the id its positions carry.
    pub fn add(&mut self, name: &str, origin: Origin) -> Result<FileId> {
        if self.files.contains_key(name) {
            bail!("module {name} is declared by more than one file");
        }
        let id = FileId::new(self.files.len());
        self.files.insert(name.to_string(), origin);
        Ok(id)
    }

    /// The name the module `id` was added under.
    pub fn name(&self, id: FileId) -> &str {
        self.entry(id).0
    }

    /// Where the module `id` came from.
    pub fn origin(&self, id: FileId) -> &Origin {
        self.entry(id).1
    }

    /// The id of the module added under `name`.
    pub fn id(&self, name: &str) -> Option<FileId> {
        self.files.get_index_of(name).map(FileId::new)
    }

    fn entry(&self, id: FileId) -> (&str, &Origin) {
        let (name, origin) = self
            .files
            .get_index(id.index())
            .expect("a file id indexes the table that issued it");
        (name, origin)
    }
}
