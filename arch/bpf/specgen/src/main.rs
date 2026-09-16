//! Generate the BPF ISA specification from the registry and the RFC.

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;

#[derive(Parser, Debug)]
#[command(version, about)]
struct Options {
    /// The IANA BPF Instructions registry XML.
    #[arg(long = "registry-path", env = "BIASM_BPF_REGISTRY_PATH")]
    registry_path: PathBuf,
    /// RFC 9669 as the RFC Editor's XML.
    #[arg(long = "rfc-path", env = "BIASM_BPF_RFC_XML_PATH")]
    rfc_path: PathBuf,
}

fn main() -> Result<()> {
    let opts = Options::parse();
    let registry = bpfiana::xml::read(&opts.registry_path).context("read registry")?;
    let registry = bpfiana::spec::instructions(&registry).context("load registry")?;
    let rfc = bpfrfc::xml::read(&opts.rfc_path).context("read RFC")?;
    let document = bpfrfc::spec::Document::from_xml(&rfc).context("load RFC tables")?;

    let module = bpf_specgen::spec::module(&registry, &document)?;
    let json = serde_json::to_string_pretty(&module).context("serialize module")?;
    println!("{json}");
    Ok(())
}
