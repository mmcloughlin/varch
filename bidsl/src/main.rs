use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::Parser;

#[derive(Parser)]
struct Args {
    /// Input file (.bi or .bi.json)
    #[arg(long)]
    input: PathBuf,
    /// Output file (.bi, .uni, or .rs)
    #[arg(long)]
    output: PathBuf,
    /// Suppress the per-mapping round-trip proof lemmas (emitted by default).
    #[arg(long = "no-proofs", action = clap::ArgAction::SetFalse)]
    proofs: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();

    let Some(name) = args.input.file_prefix().and_then(|p| p.to_str()) else {
        bail!("input path has no name: {}", args.input.display());
    };

    let mut program = bidsl::program::Program::new();
    let id = match args.input.extension() {
        Some(ext) if ext == "json" => {
            let text = std::fs::read_to_string(&args.input).context("failed to read input file")?;
            let ast = serde_json::from_str(&text).context("failed to parse JSON")?;
            program.add_ast(name, ast)?
        }
        _ => program.add_file(name, args.input.clone())?,
    };
    let file = &program.module(id).ast;

    let output = match args.output.extension() {
        Some(ext) if ext == "bi" => {
            let mut src = String::new();
            bidsl::print::Printer::new(&mut src)
                .print_bi_file(file)
                .unwrap();
            src
        }
        Some(ext) if ext == "uni" => {
            let uni_program = bidsl::linearize::linearize(file);
            let mut src = String::new();
            bidsl::print::Printer::new(&mut src)
                .print_uni_program(&uni_program)
                .unwrap();
            src
        }
        Some(ext) if ext == "json" => {
            let mut src =
                serde_json::to_string_pretty(file).context("failed to serialize JSON")?;
            src.push('\n');
            src
        }
        Some(ext) if ext == "rs" => {
            let options = bidsl::generate::CodegenOptions {
                proofs: args.proofs,
                refined_bits: false,
            };
            let mut src = String::new();
            bidsl::generate::Generator::new(&mut src)
                .with_options(options)
                .generate_file(file)
                .unwrap();
            src
        }
        _ => bail!("unknown output extension: {}", args.output.display()),
    };

    std::fs::write(&args.output, output).context("failed to write output file")?;

    Ok(())
}
