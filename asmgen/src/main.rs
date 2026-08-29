use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::Parser;

#[derive(Parser)]
struct Args {
    /// Input isaspec JSON.
    #[arg(long)]
    input_spec: PathBuf,
    /// Manifest of the encodings a semantics specification was derived for.
    #[arg(long)]
    input_semantics: PathBuf,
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
    let specifications = specifications(&args.input_semantics)?;
    asmgen::emit_crate(&sources, &specifications, &args.output_dir)
}

/// The encodings named by the manifest beside the emitted specifications.
fn specifications(path: &Path) -> Result<BTreeSet<String>> {
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}
