use std::path::PathBuf;

use anyhow::Result;
use clap::Parser as ClapParser;

use mrsschema::{build, codegen, load};

#[derive(ClapParser, Debug)]
#[command(version, about)]
struct Options {
    /// Entry-point JSON Schema file.
    #[arg(long)]
    entry: PathBuf,

    /// Schema root directory (for resolving relative refs).
    #[arg(long = "schema-root")]
    schema_root: PathBuf,
}

fn main() -> Result<()> {
    env_logger::init();
    let opts = Options::parse();

    let files = load::load(&opts.schema_root)?;
    let module = build::build(&files, &opts.entry, &opts.schema_root)?;

    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    codegen::emit(&mut out, &module)?;

    Ok(())
}
