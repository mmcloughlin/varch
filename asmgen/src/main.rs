use std::fmt::Write as _;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;

#[derive(Parser)]
struct Args {
    /// Input isaspec JSON.
    #[arg(long)]
    input_spec: PathBuf,
    /// Output `.bi` file.
    #[arg(long)]
    output: PathBuf,
}

fn main() -> Result<()> {
    let args = Args::parse();

    let sources = isaspec::Sources::new(args.input_spec);
    let program = asmgen::generate(&sources)?;

    let mut output = String::new();
    for (i, file) in program.files.iter().enumerate() {
        if i > 0 {
            output.push('\n');
        }
        writeln!(output, "===== {} =====", file.origin).unwrap();
        output.push('\n');
        bidsl::print::Printer::new(&mut output)
            .print_bi_file(file)
            .unwrap();
    }

    std::fs::write(&args.output, output).context("failed to write output file")?;

    Ok(())
}
