//! Generate an assembler/disassembler from an ISA specification.

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use bidsl::generate;
use clap::Parser;

#[derive(Parser)]
struct Args {
    /// The target's specification tree.
    #[arg(long)]
    spec_dir: PathBuf,
    /// Output directory for the asm crate's `src/` tree.
    #[arg(long)]
    output_dir: PathBuf,
    /// Remove the output directory before regenerating.
    #[arg(long)]
    clobber: bool,
    /// A header of extern declarations and the Rust path defining its items.
    #[arg(long = "extern", value_name = "RUST_PATH=HEADER")]
    externs: Vec<generate::Extern>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    if args.clobber && args.output_dir.exists() {
        fs::remove_dir_all(&args.output_dir)
            .with_context(|| format!("removing {}", args.output_dir.display()))?;
    }
    let store = isaspec::store::Store::new(args.spec_dir);
    asmgen::emit_crate(&store, &args.output_dir, &args.externs)
}
