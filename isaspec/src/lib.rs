//! Typed representation of the `isaspec` format.

use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use anyhow::{Context, Result, bail};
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

    /// All `.bi` mapping files, tagged with their role, sorted by path.
    pub fn mapping_files(&self) -> Result<Vec<MappingFile>> {
        // Layout: each role's mappings live under `mappings/<role>/`.
        // Iterate the subdirectories of `mappings/` and parse each
        // name back to a role.
        let dir = self.mappings_dir();
        let mut files = Vec::new();
        let entries = fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))?;
        for entry in entries {
            let path = entry
                .with_context(|| format!("listing {}", dir.display()))?
                .path();
            if !path.is_dir() {
                bail!(
                    "unexpected entry under {}: {}",
                    dir.display(),
                    path.display()
                );
            }
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .with_context(|| format!("non-UTF-8 subdirectory under {}", dir.display()))?;
            let role: MappingRole = name
                .parse()
                .with_context(|| format!("unrecognized mapping subdirectory {}", path.display()))?;
            files.extend(collect_bi(&path, role)?);
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(files)
    }

    /// Load and parse the spec [`Module`] from disk.
    pub fn module(&self) -> Result<Module> {
        let text = fs::read_to_string(&self.spec_path)
            .with_context(|| format!("reading {}", self.spec_path.display()))?;
        serde_json::from_str(&text).with_context(|| format!("parsing {}", self.spec_path.display()))
    }
}

/// The kind of mappings a `.bi` file carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingRole {
    /// Shared sub-mappings used across multiple encodings.
    Support,
    /// Per-entry encode/decode mapping.
    Encoding,
}

impl FromStr for MappingRole {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "support" => Ok(Self::Support),
            "encoding" => Ok(Self::Encoding),
            _ => bail!("unknown mapping role: {s}"),
        }
    }
}

/// A `.bi` mapping file alongside its [`MappingRole`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingFile {
    pub path: PathBuf,
    pub role: MappingRole,
}

fn collect_bi(dir: &Path, role: MappingRole) -> Result<Vec<MappingFile>> {
    let mut files = Vec::new();
    let entries = fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))?;
    for entry in entries {
        let path = entry
            .with_context(|| format!("listing {}", dir.display()))?
            .path();
        if path.is_file() && path.extension().is_some_and(|ext| ext == "bi") {
            files.push(MappingFile { path, role });
        }
    }
    Ok(files)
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

impl Encoding {
    /// Mask and value of the bits the encoding pins to a concrete
    /// value: `mask` covers every `0` or `1` bit, `value` carries
    /// the `1` bits.
    pub fn fixed(&self) -> Result<Fixed> {
        let mut fixed = Fixed::default();
        for seg in &self.segments {
            for (i, c) in seg.value.chars().rev().enumerate() {
                let shift = usize::from(seg.lsb) + i;
                let bit = u32::try_from(shift)
                    .ok()
                    .and_then(|s| 1u32.checked_shl(s))
                    .with_context(|| {
                        format!(
                            "segment lsb={} width={} overflows u32 encoding",
                            seg.lsb, seg.width,
                        )
                    })?;
                match c {
                    '1' => {
                        fixed.mask |= bit;
                        fixed.value |= bit;
                    }
                    '0' => fixed.mask |= bit,
                    _ => {}
                }
            }
        }
        Ok(fixed)
    }

    /// Variable segments carrying an instruction operand: those
    /// that contain at least one unconstrained bit and have a name.
    pub fn variable_named_segments(&self) -> impl Iterator<Item = &Segment> {
        self.segments
            .iter()
            .filter(|s| s.is_variable() && s.name.is_some())
    }
}

/// The fixed-bit footprint of an [`Encoding`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Fixed {
    /// Bits pinned to a concrete value.
    pub mask: u32,
    /// Concrete value of those bits.
    pub value: u32,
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

impl FieldType {
    /// An inline `bits(width)` primitive field.
    pub fn bits(width: u8) -> Self {
        Self::Primitive(Primitive::Bits { width })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Primitive {
    Bits { width: u8 },
}
