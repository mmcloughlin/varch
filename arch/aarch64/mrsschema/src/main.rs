//! Generate the AARCHMRS types from the JSON schema.

use std::{path::PathBuf, str::FromStr};

use anyhow::{Result, format_err};
use clap::Parser as ClapParser;

use mrsschema::{
    build::{self, BuildOptions},
    codegen, load,
};

#[derive(ClapParser, Debug)]
#[command(version, about)]
struct Options {
    /// Entry-point JSON Schema file.
    #[arg(long)]
    entry: PathBuf,

    /// Schema root directory (for resolving relative refs).
    #[arg(long = "schema-root")]
    schema_root: PathBuf,

    /// Rename a JSON property key to a different Rust field name in the
    /// form `from=to`. May be repeated.
    #[arg(long = "rename")]
    renames: Vec<Rename>,
}

#[derive(Debug, Clone)]
struct Rename {
    from: String,
    to: String,
}

impl FromStr for Rename {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        let (from, to) = s
            .split_once('=')
            .ok_or_else(|| format_err!("rename should be in the form 'from=to'"))?;
        Ok(Self {
            from: from.to_string(),
            to: to.to_string(),
        })
    }
}

fn main() -> Result<()> {
    env_logger::init();
    let opts = Options::parse();

    let mut build_options = BuildOptions::new();
    for r in opts.renames {
        build_options.rename(&r.from, &r.to);
    }

    let files = load::load(&opts.schema_root)?;
    let module = build::build(&files, &opts.entry, &opts.schema_root, &build_options)?;

    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    codegen::emit(&mut out, &module)?;

    Ok(())
}
