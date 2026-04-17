use std::path::PathBuf;

use aarchmrs::spec::Spec;
use anyhow::{Context, Result};
use clap::Parser as ClapParser;

#[derive(ClapParser, Debug)]
#[command(version, about)]
struct Options {
    /// Path to the extracted AARCHMRS data directory containing
    /// `Instructions.json`.
    #[arg(long = "aarchmrs")]
    aarchmrs_dir: PathBuf,
}

fn main() -> Result<()> {
    let opts = Options::parse();
    let spec = Spec::from_path(opts.aarchmrs_dir.join("Instructions.json"))
        .context("load AARCHMRS spec")?;
    let module = specgen::generate(&spec).context("generate isaspec")?;
    serde_json::to_writer_pretty(std::io::stdout().lock(), &module).context("write output")?;
    println!();
    Ok(())
}
