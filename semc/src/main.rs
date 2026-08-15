//! Command line interface to the semantics derived from Arm's pseudocode.

use std::io::{self, BufWriter, Write};
use std::path::PathBuf;
use std::thread;

use anyhow::{Context, Result, bail};
use clap::{Args, Parser as ClapParser, Subcommand};
use serde::Serialize;

use asl::program::Program;
use mra::spec::Spec;
use mra::xml;
use semc::architecture::{Coverage, Entry, Specialization};
use semc::specialize::{Outcome, Specializer};

#[derive(ClapParser, Debug)]
#[command(
    version,
    about = "Derives the semantics of AArch64 encodings from Arm's pseudocode."
)]
struct Options {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Print one encoding's semantics, or the construct that stopped them.
    Show(ShowOptions),
    /// Report what specialization makes of every encoding.
    #[command(subcommand)]
    Coverage(CoverageCommand),
}

#[derive(Subcommand, Debug)]
enum CoverageCommand {
    /// Write one JSON object per encoding.
    Dump(ReportOptions),
    /// Count the encodings in each bucket.
    Summary(ReportOptions),
}

/// The build artifacts every command reads.
#[derive(Args, Debug)]
struct Inputs {
    /// Root directory of the unpacked Arm MRA XML corpus.
    #[arg(long = "mra-path", env = "BIASM_ISA_DATA_PATH")]
    mra_path: PathBuf,
    /// The typed tree exported from the ASL bundle.
    #[arg(long = "asl-export-path", env = "BIASM_ASL_EXPORT_PATH")]
    asl_export_path: PathBuf,
}

impl Inputs {
    /// Specializes every encoding the architecture declares.
    fn specialization(&self) -> Result<Specialization> {
        let program = Program::open(&self.asl_export_path)
            .with_context(|| format!("reading {}", self.asl_export_path.display()))?;
        let spec = Spec::from_xml(&xml::Spec::new(self.mra_path.clone()))
            .context("reading the architecture")?;
        let specializer = Specializer::new(&program)?;
        Specialization::build(&spec, &specializer)
    }
}

#[derive(Args, Debug)]
struct ShowOptions {
    #[command(flatten)]
    inputs: Inputs,
    /// The encoding to report on.
    encoding: String,
}

impl ShowOptions {
    /// Returns what specialization made of the encoding named.
    fn entry<'a>(&self, specialization: &'a Specialization) -> Result<&'a Entry> {
        specialization
            .entry(&self.encoding)
            .with_context(|| format!("the architecture declares no encoding {}", self.encoding))
    }
}

#[derive(Args, Debug)]
struct ReportOptions {
    #[command(flatten)]
    inputs: Inputs,
    /// Report only the encodings the architecture files under this class.
    #[arg(long = "class")]
    class: Option<String>,
}

impl ReportOptions {
    /// Returns the entries the report covers, in encoding name order.
    ///
    /// A class the architecture does not declare is an error naming the ones it
    /// does, since filtering to nothing otherwise reads as an empty report.
    fn select<'a>(&self, specialization: &'a Specialization) -> Result<Vec<&'a Entry>> {
        let Some(class) = self.class.as_deref() else {
            return Ok(specialization.entries().iter().collect());
        };
        let declared = specialization.classes();
        if !declared.contains(class) {
            let names: Vec<&str> = declared.into_iter().collect();
            bail!(
                "the architecture declares no instruction class {class}, only {}",
                names.join(", ")
            );
        }
        Ok(specialization.in_class(class).collect())
    }
}

/// One encoding, as a report writes it.
///
/// A construct's detail and the subprograms it was met in are empty where
/// specialization built semantics, so every row carries the same fields.
#[derive(Serialize)]
struct Row<'a> {
    encoding: &'a str,
    class: &'a str,
    function: &'a str,
    bucket: &'a str,
    detail: &'a str,
    stack: &'a [String],
}

impl<'a> Row<'a> {
    fn new(entry: &'a Entry) -> Row<'a> {
        let declined = entry.outcome.as_unsupported();
        Row {
            encoding: &entry.binding.encoding,
            class: &entry.class,
            function: &entry.binding.function,
            bucket: entry.bucket().label(),
            detail: declined.map_or("", |unsupported| unsupported.detail.as_str()),
            stack: declined.map_or(&[], |unsupported| unsupported.stack.as_slice()),
        }
    }
}

fn main() -> Result<()> {
    let options = Options::parse();
    // Specialization recurses through the pseudocode it walks, so it needs far
    // more stack than a thread starts with.
    thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || run(&options))
        .context("spawning the thread the report is built on")?
        .join()
        .unwrap_or_else(|payload| std::panic::resume_unwind(payload))
}

fn run(options: &Options) -> Result<()> {
    match &options.command {
        Command::Show(options) => show(options),
        Command::Coverage(command) => coverage(command),
    }
}

/// Prints one encoding's semantics, or the construct that stopped them.
fn show(options: &ShowOptions) -> Result<()> {
    let specialization = options.inputs.specialization()?;
    let entry = options.entry(&specialization)?;
    match &entry.outcome {
        Outcome::Semantics(semantics) => print!("{semantics}"),
        Outcome::Unsupported(unsupported) => {
            println!("{} declined: {unsupported}", options.encoding);
        }
    }
    Ok(())
}

fn coverage(command: &CoverageCommand) -> Result<()> {
    match command {
        CoverageCommand::Dump(options) => dump(options),
        CoverageCommand::Summary(options) => summary(options),
    }
}

fn dump(options: &ReportOptions) -> Result<()> {
    let specialization = options.inputs.specialization()?;
    let mut out = BufWriter::new(io::stdout().lock());
    for entry in options.select(&specialization)? {
        serde_json::to_writer(&mut out, &Row::new(entry)).context("writing a row")?;
        out.write_all(b"\n").context("writing a row")?;
    }
    out.flush().context("writing the report")
}

fn summary(options: &ReportOptions) -> Result<()> {
    let specialization = options.inputs.specialization()?;
    let coverage: Coverage = options.select(&specialization)?.into_iter().collect();
    let mut out = BufWriter::new(io::stdout().lock());
    for (bucket, count) in coverage.buckets() {
        writeln!(out, "{bucket}\t{count}").context("writing the summary")?;
    }
    writeln!(out, "total\t{}", coverage.total()).context("writing the summary")?;
    out.flush().context("writing the summary")
}
