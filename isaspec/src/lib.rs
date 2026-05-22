//! Typed representation of the `isaspec` format.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// Handle to an isaspec source tree on disk.
#[derive(Debug, Clone)]
pub struct Sources {
    spec_path: PathBuf,
}

impl Sources {
    pub fn new(spec_path: PathBuf) -> Self {
        Self { spec_path }
    }

    /// Path to the spec JSON.
    pub fn spec_path(&self) -> &Path {
        &self.spec_path
    }

    /// Directory containing per-encoding bidsl mappings.
    pub fn mappings_dir(&self) -> PathBuf {
        self.spec_path.with_file_name("mappings")
    }

    /// Paths to every `.bi` mapping file, sorted lexicographically.
    pub fn mapping_paths(&self) -> Result<Vec<PathBuf>> {
        let dir = self.mappings_dir();
        let mut paths = Vec::new();
        let entries = fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))?;
        for entry in entries {
            let path = entry
                .with_context(|| format!("listing {}", dir.display()))?
                .path();
            if path.extension().is_some_and(|ext| ext == "bi") {
                paths.push(path);
            }
        }
        paths.sort();
        Ok(paths)
    }

    /// Load and parse the spec [`Module`] from disk.
    pub fn module(&self) -> Result<Module> {
        let text = fs::read_to_string(&self.spec_path)
            .with_context(|| format!("reading {}", self.spec_path.display()))?;
        serde_json::from_str(&text).with_context(|| format!("parsing {}", self.spec_path.display()))
    }
}

/// An ISA defined by its named types and per-encoding entries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Module {
    pub types: Vec<Type>,
    pub entries: Vec<Entry>,
}

/// A named IR type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Type {
    Struct(StructType),
    Enum(EnumType),
}

impl Type {
    /// The type's name, shared by both variants.
    pub fn name(&self) -> &str {
        match self {
            Self::Struct(s) => &s.name,
            Self::Enum(e) => &e.name,
        }
    }
}

/// A named struct. Used as a [`Type`] or inline as an [`Entry`]'s IR.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructType {
    pub name: String,
    pub fields: Vec<Field>,
}

/// A named enum.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnumType {
    pub name: String,
    pub variants: Vec<String>,
}

/// One concrete instruction encoding: bit layout paired with an
/// IR shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub name: String,
    pub encoding: Encoding,
    pub ir: StructType,
}

/// Bit-level layout of an instruction encoding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Encoding {
    pub segments: Vec<Segment>,
}

/// A contiguous slice of an instruction encoding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    /// LSB-based position of the slice's least-significant bit.
    pub lsb: u8,
    /// Number of bits in the slice.
    pub width: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// MSB-first bit string of length `width` with characters in
    /// `{'0', '1', 'x'}`. `0` and `1` pin the bit to a concrete
    /// value; `x` leaves it unconstrained.
    pub value: String,
}

impl Segment {
    /// True iff the segment has any unconstrained bit.
    pub fn is_variable(&self) -> bool {
        self.value.chars().any(|c| c == 'x')
    }
}

/// A named field within a struct.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: FieldType,
}

/// A field's type: either by-name to a [`Type`] or an inline primitive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FieldType {
    Named(String),
    Primitive(Primitive),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Primitive {
    Bits { width: u8 },
}
