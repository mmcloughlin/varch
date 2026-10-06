//! Running a harness executable under a runner such as an emulator.

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, ExitStatus};

use anyhow::{Context, Result, bail};

use crate::harness::Snapshot;

/// A program that runs harness executables.
///
/// For example, an emulator. Each run happens in a scratch directory of its
/// own, so runs may proceed in parallel.
#[derive(Debug)]
pub struct Runner {
    /// Path to the runner's program.
    program: PathBuf,
    /// Arguments that precede the executable's path.
    args: Vec<OsString>,
}

/// How a run of a harness executable ended.
#[derive(Debug)]
pub enum Exit {
    /// The harness returned, reporting the machine's state.
    Returned(Snapshot),
    /// The run exited unsuccessfully or was killed by a signal.
    Crashed(Crash),
}

/// A non-successful termination of a harness executable.
#[derive(Debug)]
pub struct Crash {
    /// The executable's exit status.
    pub status: ExitStatus,
    /// Standard error contents.
    pub stderr: String,
}

impl Runner {
    /// Construct a runner from its command line.
    ///
    /// Each run appends the executable's path to the command line. Fails if the
    /// command line is empty or its program is not found.
    pub fn new<I, S>(command: I) -> Result<Runner>
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        let mut command = command.into_iter().map(Into::into);
        let Some(program) = command.next() else {
            bail!("the runner is empty");
        };
        let program =
            which::which(&program).with_context(|| format!("find {}", program.display()))?;
        Ok(Runner {
            program,
            args: command.collect(),
        })
    }

    /// Run an executable.
    pub fn run(&self, executable: &[u8]) -> Result<Exit> {
        // Write the program with executable permissions.
        let scratch = tempfile::tempdir().context("create a scratch directory")?;
        let path = scratch.path().join("program");
        fs::write(&path, executable).with_context(|| format!("write {}", path.display()))?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
            .with_context(|| format!("mark {} executable", path.display()))?;

        // Run it.
        //
        // Prepare the command with the runner's arguments and the executable's
        // path. Execute in the scratch directory to isolate the run.
        let output = Command::new(&self.program)
            .args(&self.args)
            .arg(&path)
            .current_dir(scratch.path())
            .output()
            .with_context(|| format!("run {}", self.program.display()))?;
        if !output.status.success() {
            return Ok(Exit::Crashed(Crash {
                status: output.status,
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            }));
        }

        // Read the final state snapshot from the harness output.
        let snapshot =
            Snapshot::try_from(output.stdout.as_slice()).context("read harness output")?;
        Ok(Exit::Returned(snapshot))
    }
}
