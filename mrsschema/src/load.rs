//! Recursive loader for a schema root directory.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, format_err};

use crate::jsonschema::File;

/// A map from schema-root-relative path (without `.json` suffix) to the
/// file at that path.
pub type FileMap = BTreeMap<String, File>;

/// Recursively load every `*.json` file beneath `schema_root`.
pub fn load(schema_root: &Path) -> Result<FileMap> {
    let schema_root = schema_root
        .canonicalize()
        .with_context(|| format!("canonicalize schema root {}", schema_root.display()))?;

    let mut paths: Vec<PathBuf> = Vec::new();
    collect_json_files(&schema_root, &mut paths)
        .with_context(|| format!("walk schema root {}", schema_root.display()))?;
    paths.sort();

    let mut files = FileMap::new();
    for path in paths {
        let key = relative_key(&schema_root, &path)?;
        let file =
            load_file(&path).with_context(|| format!("load schema file {}", path.display()))?;
        files.insert(key, file);
    }

    log::info!("loaded {} schema files", files.len());
    Ok(files)
}

fn collect_json_files(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let path = entry.path();
        if file_type.is_dir() {
            collect_json_files(&path, out)?;
        } else if file_type.is_file() && path.extension().is_some_and(|e| e == "json") {
            out.push(path);
        }
    }
    Ok(())
}

fn relative_key(schema_root: &Path, path: &Path) -> Result<String> {
    let rel = path
        .strip_prefix(schema_root)
        .with_context(|| format!("path {} not under schema root", path.display()))?;
    let stem = rel
        .with_extension("")
        .to_str()
        .ok_or_else(|| format_err!("non-UTF-8 path {}", rel.display()))?
        .replace('\\', "/");
    Ok(stem)
}

fn load_file(path: &Path) -> Result<File> {
    let text = fs::read_to_string(path)?;
    let de = &mut serde_json::Deserializer::from_str(&text);
    let file: File = serde_path_to_error::deserialize(de)
        .map_err(|e| format_err!("at {}: {}", e.path(), e.inner()))
        .context("deserialize schema file")?;
    Ok(file)
}
