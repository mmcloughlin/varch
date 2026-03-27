use std::{path::PathBuf, str::FromStr};

use anyhow::{Result, format_err};
use clap::Parser as ClapParser;

use xmlschema::{codegen::CodegenOptions, generate};

#[derive(ClapParser, Debug)]
#[command(version, about)]
struct Options {
    /// Input XML.
    #[arg(trailing_var_arg = true, required = true)]
    input: Vec<PathBuf>,

    /// Rename tag 'from=to'. Multiple renames can be specified.
    #[arg(long = "rename")]
    renames: Vec<Rename>,

    /// Format the generated code with rustfmt.
    #[arg(long)]
    rustfmt: bool,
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
            .ok_or(format_err!("rename should be in the form 'from=to'"))?;
        Ok(Self {
            from: from.to_string(),
            to: to.to_string(),
        })
    }
}

fn main() -> Result<()> {
    env_logger::init();
    let opts = Options::parse();

    // Setup options
    let mut options = CodegenOptions::new();
    options.rustfmt = opts.rustfmt;
    for rename in opts.renames {
        options.rename(&rename.from, &rename.to);
    }

    // Generate
    let src = generate::generate_schema(&opts.input, &options)?;
    print!("{src}");

    Ok(())
}
