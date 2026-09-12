//! Generate the per-instruction ASL from the MRA corpus.

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser as ClapParser;

#[derive(ClapParser, Debug)]
#[command(version, about)]
struct Options {
    /// Root directory of the unpacked Arm MRA XML corpus.
    #[arg(long = "mra-path")]
    mra_path: PathBuf,
}

fn main() -> Result<()> {
    let opts = Options::parse();
    let xml_spec = mra::xml::Spec::new(opts.mra_path);
    let spec = mra::spec::Spec::from_xml(&xml_spec).context("load MRA spec")?;
    print!("{}", aslgen::generator::program(&spec));
    Ok(())
}
