use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use bidsl::bi::{File, FileId};
use bidsl::diag::Reported;
use bidsl::generate::{CodegenOptions, Generator};
use bidsl::linearize::linearize;
use bidsl::print::Printer;
use bidsl::program::Program;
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

    let mut program = Program::new();
    let id = match args.input.extension() {
        Some(ext) if ext == "json" => {
            let text = std::fs::read_to_string(&args.input).context("failed to read input file")?;
            let ast = serde_json::from_str(&text).context("failed to parse JSON")?;
            program.add_ast(name, ast)?
        }
        _ => program.add_file(name, args.input.clone())?,
    };
    let file = &program.module(id).ast;

    let options = CodegenOptions {
        proofs: args.proofs,
        refined_bits: false,
    };
    let output = match args.output.extension() {
        Some(ext) if ext == "bi" => to_bi(file),
        Some(ext) if ext == "uni" => to_uni(&program, id)?,
        Some(ext) if ext == "json" => to_json(file)?,
        Some(ext) if ext == "rs" => to_rust(&program, id, options)?,
        _ => bail!("unknown output extension: {}", args.output.display()),
    };

    std::fs::write(&args.output, output).context("failed to write output file")?;

    Ok(())
}

/// The AST printed back as bidsl source.
fn to_bi(file: &File) -> String {
    let mut src = String::new();
    Printer::new(&mut src).print_bi_file(file).unwrap();
    src
}

/// The AST linearized and printed as unidirectional functions.
fn to_uni(program: &Program, id: FileId) -> Result<String> {
    let uni = linearize(&program.module(id).ast).reported(program)?;
    let mut src = String::new();
    Printer::new(&mut src).print_uni_program(&uni).unwrap();
    Ok(src)
}

/// The AST as pretty JSON, ending in a newline.
fn to_json(file: &File) -> Result<String> {
    let mut src = serde_json::to_string_pretty(file).context("failed to serialize JSON")?;
    src.push('\n');
    Ok(src)
}

/// The AST rendered as Verus Rust.
fn to_rust(program: &Program, id: FileId, options: CodegenOptions) -> Result<String> {
    let mut src = String::new();
    Generator::new(&mut src)
        .with_options(options)
        .generate_file(&program.module(id).ast)
        .reported(program)?;
    Ok(src)
}
