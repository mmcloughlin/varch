use std::{fs::File, io::BufReader, path::Path};

use anyhow::{Context, Result};
use quick_xml::de::from_reader;

use crate::schema::Rfc;

/// Read the RFC XML into its schema types.
pub fn read<P: AsRef<Path>>(path: P) -> Result<Rfc> {
    let path = path.as_ref();
    let f = File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
    let r = BufReader::new(f);
    from_reader(r).with_context(|| format!("failed to parse {}", path.display()))
}
