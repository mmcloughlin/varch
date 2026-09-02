use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use bidsl::bi::{File, FileId};
use bidsl::derive;
use bidsl::diag::{Error, Reported};
use bidsl::generate::{CodegenOptions, Crate};
use bidsl::print;
use bidsl::program::Program;
use bidsl::project;
use clap::{Parser, Subcommand};

#[derive(Parser)]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Dump a single module's intermediate representation (source, AST, or unidirectional functions).
    Dump(DumpArgs),
    /// Write a set of modules as a Rust crate.
    Generate(GenerateArgs),
}

#[derive(clap::Args)]
struct DumpArgs {
    /// Input file (.bi source or .json AST)
    input: PathBuf,
    /// Output file (.bi, .json, or .uni)
    #[arg(long)]
    output: PathBuf,
}

#[derive(clap::Args)]
struct GenerateArgs {
    /// Input files (.bi), one per module
    #[arg(required = true)]
    input: Vec<PathBuf>,
    /// Directory the modules are written to
    #[arg(long)]
    out_dir: PathBuf,
    /// File declaring the modules, written beside that directory
    #[arg(long)]
    module_list: PathBuf,
    /// Suppress the per-mapping round-trip proof lemmas (emitted by default).
    #[arg(long = "no-proofs", action = clap::ArgAction::SetFalse)]
    proofs: bool,
}

fn main() -> Result<()> {
    match Args::parse().command {
        Command::Dump(args) => dump(&args),
        Command::Generate(args) => generate(&args),
    }
}

fn module_name(path: &Path) -> Result<&str> {
    path.file_prefix()
        .and_then(|p| p.to_str())
        .with_context(|| format!("input path has no name: {}", path.display()))
}

fn dump(args: &DumpArgs) -> Result<()> {
    // Read input, either source or serialized AST.
    let name = module_name(&args.input)?.to_string();
    let mut program = Program::new();
    let id = if args.input.extension().is_some_and(|ext| ext == "json") {
        let text = fs::read_to_string(&args.input)
            .with_context(|| format!("reading {}", args.input.display()))?;
        let ast = serde_json::from_str(&text)
            .with_context(|| format!("parsing {}", args.input.display()))?;
        program.add_ast(&name, ast)?
    } else {
        program.add_file(&name, args.input.clone())?
    };
    let file = &program.module(id).ast;

    // Write to the selected format based on the output file extension.
    let output = match args.output.extension() {
        Some(ext) if ext == "bi" => to_bi(file),
        Some(ext) if ext == "uni" => to_uni(&program, id)?,
        Some(ext) if ext == "json" => to_json(file)?,
        Some(ext) if ext == "analysis" => to_analysis(file).reported(&program)?,
        _ => bail!("unknown output extension: {}", args.output.display()),
    };

    fs::write(&args.output, output).with_context(|| format!("writing {}", args.output.display()))
}

fn generate(args: &GenerateArgs) -> Result<()> {
    let options = CodegenOptions {
        proofs: args.proofs,
    };

    let mut generated = Crate::new();
    for input in &args.input {
        let name = module_name(input)?.to_string();
        let dest = PathBuf::from(format!("{name}.rs"));
        generated.add_file(&name, input.clone(), dest)?;
    }

    generated.write(&args.out_dir, options)?;
    generated.write_module_list(&args.module_list)
}

/// The AST printed back as bidsl source.
fn to_bi(file: &File) -> String {
    let mut src = String::new();
    print::bi::Writer::new(&mut src).file(file).unwrap();
    src
}

/// What must hold of each mapping the AST defines.
fn to_analysis(file: &File) -> Result<String, Error> {
    let analyses = derive::analyze_module(file)?;
    let mut src = String::new();
    print::analysis::Writer::new(&mut src)
        .analyses(&analyses)
        .unwrap();
    Ok(src)
}

/// The AST lowered and printed as unidirectional functions.
fn to_uni(program: &Program, id: FileId) -> Result<String> {
    let uni = project::module(program, id).reported(program)?;
    let mut src = String::new();
    print::uni::Writer::new(&mut src).program(&uni).unwrap();
    Ok(src)
}

/// The AST as pretty JSON, ending in a newline.
fn to_json(file: &File) -> Result<String> {
    let mut src = serde_json::to_string_pretty(file).context("failed to serialize JSON")?;
    src.push('\n');
    Ok(src)
}
