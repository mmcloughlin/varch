//! Command line interface writing the target machine's state as ASL.

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser as ClapParser;

use asl::profile::{Profile, TargetState};

#[derive(ClapParser, Debug)]
#[command(version, about = "Writes the state the target machine runs in as ASL.")]
struct Options {
    /// The target machine profile.
    #[arg(long = "profile-dir", env = "VARCH_ASL_PROFILE_DIR")]
    profile_dir: PathBuf,
}

fn main() -> Result<()> {
    let options = Options::parse();
    let profile = Profile::new(options.profile_dir);
    let target = TargetState::open(&profile.state_table())?;
    let output = profile.state();
    fs::write(&output, target.asl()).with_context(|| format!("writing {}", output.display()))
}
