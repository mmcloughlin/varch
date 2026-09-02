//! Command line interface writing the target machine's state as ASL.

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser as ClapParser;

use asl::profile::TargetState;

#[derive(ClapParser, Debug)]
#[command(version, about = "Writes the state the target machine runs in as ASL.")]
struct Options {
    /// The table describing the state the target machine runs in.
    #[arg(long = "table-path", env = "BIASM_ASL_PROFILE_STATE_TABLE_PATH")]
    table_path: PathBuf,
    /// The ASL file to write.
    #[arg(long = "output-path", env = "BIASM_ASL_PROFILE_STATE_PATH")]
    output_path: PathBuf,
}

fn main() -> Result<()> {
    let options = Options::parse();
    let target = TargetState::open(&options.table_path)?;
    fs::write(&options.output_path, target.asl())
        .with_context(|| format!("writing {}", options.output_path.display()))
}
