//! Shared helpers for accessing test dependencies.

#![allow(
    dead_code,
    reason = "each test binary compiles the module and uses a different part of it"
)]

use std::path::PathBuf;

/// The exported ASL program.
pub(crate) fn asl_export_path() -> PathBuf {
    file_from_env("BIASM_ASL_EXPORT_PATH")
}

/// The `aslref` binary.
pub(crate) fn aslref_path() -> PathBuf {
    file_from_env("BIASM_ASLREF_PATH")
}

/// The seed a differential run draws its randomness with.
///
/// Drawn afresh by default, so runs explore new states over time, and read
/// from `BIASM_DIFFERENTIAL_SEED` to replay one that failed. A run reports
/// the seed it used either way.
pub(crate) fn differential_seed() -> u64 {
    match std::env::var("BIASM_DIFFERENTIAL_SEED") {
        Ok(value) => value
            .parse()
            .unwrap_or_else(|err| panic!("BIASM_DIFFERENTIAL_SEED is not a seed: {err}")),
        Err(_) => rand::random(),
    }
}

/// The target machine profile, patched over the bundle.
pub(crate) fn asl_profile_path() -> PathBuf {
    file_from_env("BIASM_ASL_PROFILE_PATH")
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
