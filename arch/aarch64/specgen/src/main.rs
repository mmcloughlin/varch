//! Command line interface to the ISA specification derived from the MRA.

use std::io::{self, BufWriter, Write};
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Args, Parser as ClapParser, Subcommand};
use serde::Serialize;

use aarch64_specgen::generator::Generator;
use aarch64_specgen::triage::{Entry, Triage};
use mra::spec::Spec;
use mra::xml;

#[derive(ClapParser, Debug)]
#[command(
    version,
    about = "Derives the AArch64 ISA specification from Arm's machine-readable architecture."
)]
struct Options {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Write the specification of every encoding in scope that classifies.
    Generate(GenerateOptions),
    /// Report what classification makes of every encoding in scope.
    #[command(subcommand)]
    Coverage(CoverageCommand),
}

#[derive(Subcommand, Debug)]
enum CoverageCommand {
    /// Write one JSON object per encoding.
    Dump(Inputs),
    /// Count the encodings in each bucket.
    Summary(Inputs),
}

/// The inputs every command reads.
#[derive(Args, Debug)]
struct Inputs {
    /// Root directory of the unpacked Arm MRA XML corpus.
    #[arg(long = "mra-path", env = "BIASM_ISA_DATA_PATH")]
    mra: PathBuf,
}

impl Inputs {
    /// Read the architecture.
    fn spec(&self) -> Result<Spec> {
        Spec::from_xml(&xml::Spec::new(self.mra.clone())).context("load MRA spec")
    }
}

#[derive(Args, Debug)]
struct GenerateOptions {
    #[command(flatten)]
    inputs: Inputs,
    /// The specification the module is written into.
    #[arg(long = "spec-dir", env = "BIASM_AARCH64_SPEC_DIR")]
    spec_dir: PathBuf,
}

/// The data reported for one encoding.
#[derive(Serialize)]
struct Row<'a> {
    encoding: &'a str,
    page: &'a str,
    class: &'a str,
    rule: &'a str,
    bucket: &'a str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    within: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<&'a str>,
}

impl<'a> Row<'a> {
    fn new(entry: &'a Entry<'_>) -> Row<'a> {
        let unsupported = entry.outcome.as_unsupported();
        Row {
            encoding: &entry.encoding.name,
            page: &entry.page.id,
            class: &entry.class.id,
            rule: entry.rule.label(),
            bucket: entry.bucket().label(),
            within: unsupported
                .map(|unsupported| unsupported.within.iter().map(ToString::to_string).collect())
                .unwrap_or_default(),
            detail: unsupported.map(|unsupported| unsupported.detail.as_str()),
        }
    }
}

fn main() -> Result<()> {
    let options = Options::parse();
    match &options.command {
        Command::Generate(options) => generate(options),
        Command::Coverage(command) => coverage(command),
    }
}

fn generate(options: &GenerateOptions) -> Result<()> {
    let spec = options.inputs.spec()?;
    let triage = Triage::build(&spec)?;
    let mut generator = Generator::new(&spec);
    for classification in triage.classified() {
        generator.add(classification)?;
    }
    let specification = generator.build()?;
    isaspec::store::Store::new(options.spec_dir.clone()).write(&specification)
}

fn coverage(command: &CoverageCommand) -> Result<()> {
    match command {
        CoverageCommand::Dump(inputs) => dump(inputs),
        CoverageCommand::Summary(inputs) => summary(inputs),
    }
}

fn dump(inputs: &Inputs) -> Result<()> {
    let spec = inputs.spec()?;
    let triage = Triage::build(&spec)?;
    let mut out = BufWriter::new(io::stdout().lock());
    for entry in triage.entries() {
        serde_json::to_writer(&mut out, &Row::new(entry)).context("writing a row")?;
        out.write_all(b"\n").context("writing a row")?;
    }
    out.flush().context("writing the report")
}

fn summary(inputs: &Inputs) -> Result<()> {
    let spec = inputs.spec()?;
    let coverage = Triage::build(&spec)?.coverage();
    let mut out = BufWriter::new(io::stdout().lock());
    for (bucket, count) in coverage.buckets() {
        writeln!(out, "{bucket}\t{count}").context("writing the summary")?;
    }
    writeln!(out, "total\t{}", coverage.total()).context("writing the summary")?;
    out.flush().context("writing the summary")
}
