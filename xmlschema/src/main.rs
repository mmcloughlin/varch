//! Generate schema types from sample XML.

use std::{path::PathBuf, str::FromStr};

use anyhow::{Context, Result, format_err};
use clap::Parser as ClapParser;

use xmlschema::{codegen::CodegenOptions, generate};

#[derive(ClapParser, Debug)]
#[command(version, about)]
struct Options {
    /// Input XML files or directories containing XML files.
    #[arg(trailing_var_arg = true, required = true)]
    input: Vec<PathBuf>,

    /// Rename tag 'from=to'. Multiple renames can be specified.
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
    for rename in opts.renames {
        options.rename(&rename.from, &rename.to);
    }

    // Resolve input files.
    let mut inputs = Vec::new();
    for path in &opts.input {
        if path.is_dir() {
            for entry in path.read_dir().context("failed to read input directory")? {
                let path = entry?.path();
                if let Some(ext) = path.extension()
                    && ext == "xml"
                {
                    inputs.push(path);
                }
            }
        } else {
            inputs.push(path.clone());
        }
    }
    inputs.sort();

    // Generate
    let src = generate::generate_schema(&inputs, &options)?;
    print!("{src}");

    Ok(())
}
