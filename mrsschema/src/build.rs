//! Translate loaded JSON Schema files into the [`crate::schema`] IR.

use std::path::Path;

use anyhow::Result;

use crate::{load::FileMap, schema::Module};

/// Build a [`Module`] from the reachable subset of schemas starting at `entry`.
pub fn build(_files: &FileMap, _entry: &Path, _schema_root: &Path) -> Result<Module> {
    // TODO: implement
    Ok(Module::default())
}
