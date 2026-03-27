use std::path::PathBuf;

use anyhow::Result;

pub mod schema;

pub fn mra_root() -> Result<PathBuf> {
    let path = std::env::var("BIASM_ISA_DATA_PATH")?;
    Ok(PathBuf::from(path))
}
