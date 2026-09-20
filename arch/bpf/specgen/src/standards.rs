//! The standards the specification is derived from.

use std::path::Path;

use anyhow::{Context as _, Result};
use bpf_iana::spec::Instruction;
use bpf_rfc::spec::Document;

/// The IANA registry and RFC 9669.
#[derive(Debug)]
pub struct Standards {
    pub registry: Vec<Instruction>,
    pub document: Document,
}

impl Standards {
    /// Read the standards from the registry and RFC files.
    pub fn read(registry_path: &Path, rfc_path: &Path) -> Result<Standards> {
        let registry = bpf_iana::xml::read(registry_path).context("read registry")?;
        let rfc = bpf_rfc::xml::read(rfc_path).context("read RFC")?;
        Ok(Standards {
            registry: bpf_iana::spec::instructions(&registry).context("load registry")?,
            document: Document::from_xml(&rfc).context("load RFC tables")?,
        })
    }
}
