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
}

fn main() -> Result<()> {
    let args = Args::parse();

    let input_text = std::fs::read_to_string(&args.input).context("failed to read input file")?;
    let program = match args.input.extension() {
        Some(ext) if ext == "json" => bidsl::bi::Program::from_json(&input_text)?,
        _ => {
            let origin = bidsl::bi::Origin::Path(args.input.clone());
            let file = bidsl::parse::Parser::new().parse(&input_text, origin)?;
            bidsl::bi::Program::from_file(file)
        }
    };

    let output = match args.output.extension() {
        Some(ext) if ext == "bi" => {
            let mut src = String::new();
            bidsl::print::Printer::new(&mut src)
                .print_bi_program(&program)
                .unwrap();
            src
        }
        Some(ext) if ext == "uni" => {
            let uni_program = bidsl::linearize::linearize(&program);
            let mut src = String::new();
            bidsl::print::Printer::new(&mut src)
                .print_uni_program(&uni_program)
                .unwrap();
            src
        }
        Some(ext) if ext == "json" => program.to_json()?,
        Some(ext) if ext == "rs" => {
            let mut src = String::new();
            bidsl::generate::Generator::new(&mut src)
                .generate(&program)
                .unwrap();
            src
        }
        _ => bail!("unknown output extension: {}", args.output.display()),
    };

    std::fs::write(&args.output, output).context("failed to write output file")?;

    Ok(())
}
