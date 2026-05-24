use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;

#[derive(Parser)]
struct Args {
    /// Input isaspec JSON.
    #[arg(long)]
    input_spec: PathBuf,
    /// Output directory for the asm crate's `src/` tree.
    #[arg(long)]
    output_dir: PathBuf,
    /// Remove the output directory before regenerating.
    #[arg(long)]
    clobber: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    if args.clobber && args.output_dir.exists() {
        fs::remove_dir_all(&args.output_dir)
            .with_context(|| format!("removing {}", args.output_dir.display()))?;
    }
    let sources = isaspec::Sources::new(args.input_spec);
    asmgen::emit_crate(&sources, &args.output_dir)
}
