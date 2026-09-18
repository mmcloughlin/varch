//! A specification as stored on disk.

use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use anyhow::{Context, Result, bail};

use crate::{Module, Semantics};

/// One target's specification as stored on disk.
#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn spec_path(&self) -> PathBuf {
        self.dir.join("isa.json")
    }

    /// Directory containing per-encoding bidsl mappings.
    fn mappings_dir(&self) -> PathBuf {
        self.dir.join("mappings")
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
        let path = self.spec_path();
        let text =
            fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
    }

    /// Path to the semantics manifest.
    fn semantics_path(&self) -> PathBuf {
        self.dir.join("semantics.json")
    }

    /// Load and parse the [`Semantics`] manifest from disk.
    pub fn semantics(&self) -> Result<Semantics> {
        let path = self.semantics_path();
        let text =
            fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
    }

    /// Write the [`Semantics`] manifest to disk.
    pub fn write_semantics(&self, semantics: &Semantics) -> Result<()> {
        let path = self.semantics_path();
        let mut text = serde_json::to_string_pretty(semantics)
            .context("serializing the semantics manifest")?;
        text.push('\n');
        fs::write(&path, text).with_context(|| format!("writing {}", path.display()))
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
