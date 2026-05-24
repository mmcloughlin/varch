use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;

#[derive(Parser)]
struct Args {
    /// Input isaspec JSON.
    #[arg(long)]
    input_spec: PathBuf,
    /// Output directory for the asm crate's `src/` tree.
    #[arg(long)]
    output_dir: PathBuf,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let sources = isaspec::Sources::new(args.input_spec);
    asmgen::emit_crate(&sources, &args.output_dir)
}
