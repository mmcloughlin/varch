//! Shared helpers for accessing test dependencies.

#![allow(
    dead_code,
    reason = "each test binary compiles the module and uses a different part of it"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

use asl::differential::Machine;
use asl::profile::TargetState;
use asl::program::Program;
use mra::spec::Spec;
use mra::xml;
use semc::specialize::Specializer;

/// The architecture, as a test reads it.
pub(crate) struct Architecture {
    pub(crate) program: Program,
    pub(crate) spec: Spec,
    pub(crate) target: TargetState,
}

impl Architecture {
    /// Opens the exported ASL and the MRA the architecture is described by.
    pub(crate) fn open() -> Architecture {
        Architecture {
            program: Program::open(&asl_export_path()).unwrap_or_else(|err| panic!("{err:#}")),
            spec: Spec::from_xml(&xml::Spec::new(isa_data_path()))
                .expect("reading the architecture"),
            target: TargetState::open(&asl_profile_state_table_path())
                .unwrap_or_else(|err| panic!("{err:#}")),
        }
    }

    /// A specializer for this architecture, targeting the profile's machine.
    pub(crate) fn specializer(&self) -> Specializer<'_> {
        Specializer::new(&self.program, &self.target).unwrap_or_else(|err| panic!("{err:#}"))
    }
}

/// The exported ASL program.
pub(crate) fn asl_export_path() -> PathBuf {
    file_from_env("BIASM_ASL_EXPORT_PATH")
}

/// The `aslref` binary.
pub(crate) fn aslref_path() -> PathBuf {
    file_from_env("BIASM_ASLREF_PATH")
}

/// The environment variable a seed is replayed from.
const TEST_SEED_ENV_VAR: &str = "BIASM_TEST_SEED";

/// The random seed a test draws its values from, printed as it runs.
///
/// Drawn afresh by default, so runs explore new values over time, and read
/// from `BIASM_TEST_SEED` to replay one that failed.
pub(crate) fn test_seed() -> u64 {
    let seed = match std::env::var(TEST_SEED_ENV_VAR) {
        Ok(value) => value
            .parse()
            .unwrap_or_else(|err| panic!("{TEST_SEED_ENV_VAR} is not a seed: {err}")),
        Err(_) => rand::random(),
    };
    println!("seed: {seed} (replay with {TEST_SEED_ENV_VAR}={seed})");
    seed
}

/// The target machine, as the reference implementation runs it.
///
/// Arm's pseudocode without the profile's overrides. Therefore, the comparison
/// checks the overrides along with the specializer.
pub(crate) fn target_machine() -> Machine {
    let mut sources = asl_bundle_paths();
    sources.push(asl_profile_state_path());
    sources.push(asl_profile_implementation_path());
    Machine {
        sources,
        patches: vec![asl_profile_processor_path()],
    }
}

/// What the target processor implements, patched over the bundle.
pub(crate) fn asl_profile_processor_path() -> PathBuf {
    file_from_env("BIASM_ASL_PROFILE_PROCESSOR_PATH")
}

/// Implementation-defined behavior determined by the profile.
pub(crate) fn asl_profile_implementation_path() -> PathBuf {
    file_from_env("BIASM_ASL_PROFILE_IMPLEMENTATION_PATH")
}

/// The state the target machine runs in, type checked with the bundle.
pub(crate) fn asl_profile_state_path() -> PathBuf {
    file_from_env("BIASM_ASL_PROFILE_STATE_PATH")
}

/// The table describing the state the target machine runs in.
pub(crate) fn asl_profile_state_table_path() -> PathBuf {
    file_from_env("BIASM_ASL_PROFILE_STATE_TABLE_PATH")
}

/// The MRA the architecture is read from.
pub(crate) fn isa_data_path() -> PathBuf {
    directory_from_env("BIASM_ISA_DATA_PATH")
}

/// The ASL files `aslref` type checks together, which is the whole bundle.
///
/// The reference takes its inputs in order, and the bundle's own build gives
/// no significance to which, so they are sorted.
pub(crate) fn asl_bundle_paths() -> Vec<PathBuf> {
    let dir = directory_from_env("BIASM_ASL_DIR");
    let entries =
        std::fs::read_dir(&dir).unwrap_or_else(|err| panic!("reading {}: {err}", dir.display()));
    let mut files: Vec<PathBuf> = entries
        .map(|entry| entry.expect("a directory entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "asl"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no ASL in {}", dir.display());
    files
}

/// Format Verus source with `verusfmt`, returning diagnostics on error.
///
/// The name distinguishes one case's scratch file from another's.
pub(crate) fn verusfmt(name: &str, source: &str) -> Result<String, String> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("verusfmt");
    std::fs::create_dir_all(&dir).expect("creating the scratch directory");
    let path = dir.join(format!("{name}.rs"));
    std::fs::write(&path, source).expect("writing the source");
    let output = Command::new("verusfmt")
        .arg(&path)
        .output()
        .expect("running verusfmt");
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    Ok(std::fs::read_to_string(&path).expect("reading the formatted source"))
}

/// Run a test body on a thread with room for the deepest declaration.
///
/// The export nests deeply enough to overflow a default test thread, and
/// specializing recurses further still.
pub(crate) fn on_a_deep_stack(body: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(body)
        .expect("spawning the test thread")
        .join()
        .unwrap_or_else(|payload| std::panic::resume_unwind(payload));
}

/// The path an environment variable names, which has to be a file.
fn file_from_env(variable: &str) -> PathBuf {
    let path = path_from_env(variable);
    assert!(
        path.is_file(),
        "{variable} names {}, which is not a file; run the build pipeline",
        path.display()
    );
    path
}

/// The path an environment variable names, which has to be a directory.
fn directory_from_env(variable: &str) -> PathBuf {
    let path = path_from_env(variable);
    assert!(
        path.is_dir(),
        "{variable} names {}, which is not a directory; run the build pipeline",
        path.display()
    );
    path
}

/// The path an environment variable names.
fn path_from_env(variable: &str) -> PathBuf {
    let value = std::env::var(variable)
        .unwrap_or_else(|_| panic!("{variable} is not set; run the build pipeline"));
    PathBuf::from(value)
}
