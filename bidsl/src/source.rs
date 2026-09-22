//! Source files, positions, and the AST nodes that carry them.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

use anyhow::{Result, bail};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

/// A file's index in a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileId(u32);

impl FileId {
    /// The file at `index`.
    pub fn new(index: usize) -> Self {
        Self(u32::try_from(index).expect("a program has fewer than 4 billion files"))
    }

    /// This file's index.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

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

/// A line and column in source text (1-based).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineCol {
    pub line: u32,
    pub col: u32,
}

impl LineCol {
    /// The line and column a parser reports.
    pub fn at(line: usize, col: usize) -> Self {
        Self {
            line: u32::try_from(line).expect("source has fewer than 4 billion lines"),
            col: u32::try_from(col).expect("source line is shorter than 4 billion columns"),
        }
    }
}

/// Where in a program a piece of syntax is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Loc {
    pub file: FileId,
    pub line_col: LineCol,
}

/// The position of a piece of syntax.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Pos {
    /// Written in the source at this location.
    Loc(Loc),
    /// Produced by a generator, so written nowhere.
    Synthetic,
    /// The position is not known.
    #[default]
    Unknown,
}

/// A node annotated with its position.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Positioned<T> {
    #[serde(skip)]
    pub pos: Pos,
    #[serde(flatten)]
    pub x: T,
}

impl<T> Positioned<T> {
    pub fn new(pos: Pos, x: T) -> Self {
        Self { pos, x }
    }

    pub fn synthetic(x: T) -> Self {
        Self::new(Pos::Synthetic, x)
    }
}

impl<T: PartialEq> PartialEq for Positioned<T> {
    fn eq(&self, other: &Self) -> bool {
        self.x == other.x
    }
}

/// A name and its position.
///
/// Comparison, hashing and serialization see the name alone, not the position.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct Ident {
    name: String,
    pos: Pos,
}

impl Ident {
    pub fn new(name: impl Into<String>, pos: Pos) -> Self {
        Self {
            name: name.into(),
            pos,
        }
    }

    pub fn synthetic(name: impl Into<String>) -> Self {
        Self::new(name, Pos::Synthetic)
    }

    pub fn pos(&self) -> Pos {
        self.pos
    }

    /// The name alone.
    pub fn as_str(&self) -> &str {
        &self.name
    }
}

impl fmt::Display for Ident {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

impl PartialEq for Ident {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for Ident {}

impl Hash for Ident {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name.hash(state);
    }
}

// The serialized form is the bare name, so a deserialized identifier has no
// position to restore. serde's `from`/`into` take these owned conversions.
impl From<String> for Ident {
    fn from(name: String) -> Self {
        Self {
            name,
            pos: Pos::Unknown,
        }
    }
}

impl From<Ident> for String {
    fn from(ident: Ident) -> Self {
        ident.name
    }
}
