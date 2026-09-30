//! A specification as stored on disk.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{Mapping, MappingRole, Module, Semantics, Specification, Syntax};

/// One target's specification as stored on disk.
#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Create the store's directory where it does not exist.
    fn create_dir(&self) -> Result<()> {
        fs::create_dir_all(&self.dir).with_context(|| format!("creating {}", self.dir.display()))
    }

    fn module_path(&self) -> PathBuf {
        self.dir.join("isa.json")
    }

    /// Directory containing per-encoding bidsl mappings.
    fn mappings_dir(&self) -> PathBuf {
        self.dir.join("mappings")
    }

    fn mapping_path(&self, role: MappingRole, name: &str) -> PathBuf {
        let role: &str = role.into();
        self.mappings_dir().join(role).join(format!("{name}.bi"))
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

    /// Write the mappings, replacing every mapping in the store.
    pub fn write_mappings(&self, mappings: &[Mapping]) -> Result<()> {
        // Replace the mappings directory with an empty one.
        let dir = self.mappings_dir();
        if dir.exists() {
            fs::remove_dir_all(&dir).with_context(|| format!("removing {}", dir.display()))?;
        }
        fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;

        // Write each mapping under its role's directory.
        for mapping in mappings {
            let path = self.mapping_path(mapping.role, &mapping.name);
            let parent = path.parent().expect("a mapping path has a parent");
            fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
            fs::write(&path, &mapping.text)
                .with_context(|| format!("writing {}", path.display()))?;
        }
        Ok(())
    }

    /// Load and parse the spec [`Module`] from disk.
    pub fn module(&self) -> Result<Module> {
        read_json(&self.module_path())
    }

    /// Write the module.
    pub fn write_module(&self, module: &Module) -> Result<()> {
        self.create_dir()?;
        write_json(&self.module_path(), module)
    }

    /// Path to the semantics manifest.
    fn semantics_path(&self) -> PathBuf {
        self.dir.join("semantics.json")
    }

    /// Load and parse the [`Semantics`] manifest from disk.
    pub fn semantics(&self) -> Result<Option<Semantics>> {
        read_optional_json(&self.semantics_path())
    }

    /// Write the semantics manifest.
    pub fn write_semantics(&self, semantics: &Semantics) -> Result<()> {
        self.create_dir()?;
        write_json(&self.semantics_path(), semantics)
    }

    /// Path to the assembly syntax.
    fn syntax_path(&self) -> PathBuf {
        self.dir.join("syntax.json")
    }

    /// Load and parse the [`Syntax`] from disk.
    pub fn syntax(&self) -> Result<Option<Syntax>> {
        read_optional_json(&self.syntax_path())
    }

    /// Write the syntax, or remove it where there is none.
    fn write_syntax(&self, syntax: Option<&Syntax>) -> Result<()> {
        self.create_dir()?;
        write_optional_json(&self.syntax_path(), syntax)
    }

    /// Write the specification.
    ///
    /// Replaces any existing specification in the store.
    pub fn write(&self, specification: &Specification) -> Result<()> {
        self.write_module(&specification.module)?;
        self.write_mappings(&specification.mappings)?;
        self.write_syntax(specification.syntax.as_ref())
    }
}

/// Read and parse a JSON file.
fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}

/// Read and parse a JSON file that may be absent.
fn read_optional_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    if !path.exists() {
        return Ok(None);
    }
    read_json(path).map(Some)
}

/// Write a value as pretty-printed JSON ending in a newline.
fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let mut text = serde_json::to_string_pretty(value)
        .with_context(|| format!("serializing {}", path.display()))?;
    text.push('\n');
    fs::write(path, text).with_context(|| format!("writing {}", path.display()))
}

/// Write a value as JSON, or remove the file where there is none.
fn write_optional_json<T: Serialize>(path: &Path, value: Option<&T>) -> Result<()> {
    match value {
        Some(value) => write_json(path, value),
        None if path.exists() => {
            fs::remove_file(path).with_context(|| format!("removing {}", path.display()))
        }
        None => Ok(()),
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
