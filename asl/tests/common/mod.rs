//! Shared helpers for accessing test dependencies.

#![allow(
    dead_code,
    reason = "each test binary compiles the module and uses a different part of it"
)]

use std::path::PathBuf;

use asl::differential::Machine;

/// The target machine, as the reference implementation runs it.
pub(crate) fn target_machine() -> Machine {
    let mut sources = asl_bundle_paths();
    sources.push(asl_profile_state_path());
    sources.push(asl_profile_implementation_path());
    Machine {
        sources,
        patches: vec![asl_profile_processor_path()],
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
