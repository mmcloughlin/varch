//! Command line interface to the semantics derived from Arm's pseudocode.

use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::PathBuf;
use std::thread;

use anyhow::{Context, Result, bail};
use clap::{Args, Parser as ClapParser, Subcommand};
use serde::Serialize;

use asl::profile::{Profile, TargetState};
use asl::program::Program;
use isaspec::store::Store;
use mra::spec::Spec;
use mra::xml;
use semc::architecture::{Coverage, Entry, Specialization};
use semc::emit::library::Library;
use semc::emit::{Emitter, Specifications};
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
    /// Write the Verus specification of every encoding that emits one.
    Emit(EmitOptions),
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
    #[arg(long = "mra-path", env = "VARCH_ISA_DATA_PATH")]
    mra: PathBuf,
    /// The typed tree exported from the ASL bundle.
    #[arg(long = "asl-export-path", env = "VARCH_ASL_EXPORT_PATH")]
    asl_export: PathBuf,
    /// The target machine profile.
    #[arg(long = "profile-dir", env = "VARCH_ASL_PROFILE_DIR")]
    profile_dir: PathBuf,
}

impl Inputs {
    /// The typed tree exported from the ASL bundle.
    fn program(&self) -> Result<Program> {
        Program::open(&self.asl_export)
            .with_context(|| format!("reading {}", self.asl_export.display()))
    }

    /// Read the architecture and specialize every encoding it declares.
    fn specialization(&self, program: &Program) -> Result<Specialization> {
        let spec = Spec::from_xml(&xml::Spec::new(self.mra.clone()))
            .context("reading the architecture")?;
        let profile = Profile::new(self.profile_dir.clone());
        let target = TargetState::open(&profile.state_table())?;
        let specializer = Specializer::new(program, &target)?;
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
    fn entry<'a>(&self, specialization: &'a Specialization) -> Result<&'a Entry> {
        specialization
            .entry(&self.encoding)
            .with_context(|| format!("the architecture declares no encoding {}", self.encoding))
    }
}

#[derive(Args, Debug)]
struct EmitOptions {
    #[command(flatten)]
    inputs: Inputs,
    /// Directory the generated tree is written to.
    #[arg(long = "output-dir")]
    output_dir: PathBuf,
    /// The target's specification tree.
    #[arg(long = "spec-dir", env = "VARCH_AARCH64_SPEC_DIR")]
    spec_dir: PathBuf,
    /// Remove the output directory before writing it.
    #[arg(long)]
    clobber: bool,
}

impl EmitOptions {
    fn store(&self) -> Store {
        Store::new(self.spec_dir.clone())
    }

    /// Write the manifest of derived encodings into the bundle.
    fn write_manifest(&self, specifications: &Specifications) -> Result<()> {
        let semantics = isaspec::Semantics {
            derived_encodings: specifications.encodings().keys().cloned().collect(),
        };
        self.store().write_semantics(&semantics)
    }

    /// Write each file of the tree, under the directory it is rooted at.
    fn write_tree(&self, specifications: &Specifications) -> Result<()> {
        if self.clobber && self.output_dir.exists() {
            fs::remove_dir_all(&self.output_dir)
                .with_context(|| format!("removing {}", self.output_dir.display()))?;
        }
        if self.output_dir.exists() {
            bail!("{} already exists", self.output_dir.display());
        }
        for source in specifications.sources() {
            let path = self.output_dir.join(&source.path);
            if let Some(directory) = path.parent() {
                fs::create_dir_all(directory)
                    .with_context(|| format!("creating {}", directory.display()))?;
            }
            fs::write(&path, &source.text)
                .with_context(|| format!("writing {}", path.display()))?;
        }
        Ok(())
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
    /// The entries the report covers, in encoding name order.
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

/// The data reported for one encoding.
#[derive(Serialize)]
struct Row<'a> {
    encoding: &'a str,
    class: &'a str,
    function: &'a str,
    bucket: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stack: Option<&'a [String]>,
}

impl<'a> Row<'a> {
    fn new(entry: &'a Entry) -> Row<'a> {
        let declined = entry.outcome.as_unsupported();
        Row {
            encoding: &entry.binding.encoding,
            class: &entry.class,
            function: &entry.binding.function,
            bucket: entry.bucket().label(),
            detail: declined.map(|unsupported| unsupported.detail.as_str()),
            stack: declined.map(|unsupported| unsupported.stack.as_slice()),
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
        Command::Emit(options) => emit(options),
    }
}

fn show(options: &ShowOptions) -> Result<()> {
    let program = options.inputs.program()?;
    let specialization = options.inputs.specialization(&program)?;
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
    let program = options.inputs.program()?;
    let specialization = options.inputs.specialization(&program)?;
    let mut out = BufWriter::new(io::stdout().lock());
    for entry in options.select(&specialization)? {
        serde_json::to_writer(&mut out, &Row::new(entry)).context("writing a row")?;
        out.write_all(b"\n").context("writing a row")?;
    }
    out.flush().context("writing the report")
}

fn summary(options: &ReportOptions) -> Result<()> {
    let program = options.inputs.program()?;
    let specialization = options.inputs.specialization(&program)?;
    let coverage: Coverage = options.select(&specialization)?.into_iter().collect();
    let mut out = BufWriter::new(io::stdout().lock());
    for (bucket, count) in coverage.buckets() {
        writeln!(out, "{bucket}\t{count}").context("writing the summary")?;
    }
    writeln!(out, "total\t{}", coverage.total()).context("writing the summary")?;
    out.flush().context("writing the summary")
}

fn emit(options: &EmitOptions) -> Result<()> {
    let program = options.inputs.program()?;
    let specialization = options.inputs.specialization(&program)?;
    let library = Library::checked(&program)?;
    let module = options.store().module()?;
    let specifications =
        Emitter::new(&library).architecture(&program, specialization.specified(&module))?;
    options.write_tree(&specifications)?;
    options.write_manifest(&specifications)
}
