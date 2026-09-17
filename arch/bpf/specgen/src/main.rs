//! Generate the BPF ISA specification from the standards.

use std::path::PathBuf;

use anyhow::{Context, Result};
use bpf_specgen::standards::Standards;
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
    let standards = Standards::read(&opts.registry_path, &opts.rfc_path)?;
    let module = bpf_specgen::spec::build_module(&standards)?;
    let json = serde_json::to_string_pretty(&module).context("serialize module")?;
    println!("{json}");
    Ok(())
}
